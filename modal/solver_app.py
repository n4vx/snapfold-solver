"""Snapfold's postflop solver, hosted on Modal.

The solver is the Rust crate in ../solver (b-inary's postflop-solver behind
Snapfold's wrapper; AGPL, licence in solver/LICENSE). It is compiled INSIDE the
Modal image — nothing is built on his Mac — and run as a CLI:
SolverInput JSON on stdin, SolverResult JSON on stdout, progress JSON lines on
stderr (solver/src/solve.rs). The browser build in public/solver/ is the same
code; this is the fast path for deep flops.

One web endpoint (a FastAPI app), every route behind a bearer token held in the
Modal Secret "snapfold-solver-auth" (env SOLVER_TOKEN). Vercel holds the same
token as SOLVER_TOKEN and is the only caller (online/functions/analysis/status.ts):

    POST /solve      {"input": SolverInput, "meta"?: any}   -> {"callId"}
    GET  /status?id= -> {"state": running|done|failed|cancelled, "meta",
                         "progress"?, "result"?, "error"?}   (404: unknown id)
    POST /cancel?id= -> {"state": "cancelled"}

Progress lives in a modal.Dict keyed by call id. Solves run on preemptible
CPU: non-preemptible is billed at 3x, and a preempted input is restarted on
the same input by Modal, which for a 1-minute solve costs a minute.

Deploy:  modal deploy modal/solver_app.py
Bench:   modal run modal/solver_app.py::bench --spots-dir <dir> --cpus 8,16,32
"""

import json
import os
import pathlib
import subprocess
import tempfile
import time

import modal

APP_NAME = "snapfold-solver"
SOLVE_CPU = 16  # measured: 16 beat 32 on every spot (32 was 25–40% slower and 2x the price)
SOLVE_MEMORY_MB = 8192
SOLVE_TIMEOUT_S = 15 * 60

app = modal.App(APP_NAME)
progress_store = modal.Dict.from_name("snapfold-solver-progress", create_if_missing=True)

SOLVER_DIR = pathlib.Path(__file__).resolve().parent.parent / "solver"

# Rust is installed, used and removed in ONE layer, so the image that runs
# solves carries only the binary. x86-64-v3 (AVX2) covers Modal's CPU fleet.
solver_image = (
    modal.Image.debian_slim(python_version="3.12")
    .apt_install("curl", "build-essential", "git", "pkg-config", "ca-certificates")
    .add_local_dir(
        SOLVER_DIR,
        "/build/solver",
        copy=True,
        ignore=["target", "target/**", "pkg-st", "pkg-st/**", "pkg-mt", "pkg-mt/**", "bench", "bench/**"],
    )
    .run_commands(
        "curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable"
        " && cd /build/solver"
        " && RUSTFLAGS='-C target-cpu=x86-64-v3' $HOME/.cargo/bin/cargo build --release --bin solve --features native-threads"
        " && cp target/release/solve /usr/local/bin/snapfold-solve"
        " && cp LICENSE /usr/local/share/snapfold-solver-LICENSE"
        " && cd / && rm -rf /build $HOME/.cargo $HOME/.rustup"
    )
)

web_image = modal.Image.debian_slim(python_version="3.12").pip_install("fastapi[standard]")


def _run_cli(inp: dict, key: str | None) -> dict:
    """Runs the solver CLI; returns {"result": …} or {"error": "<sentence>"}."""
    with tempfile.TemporaryFile("w+") as out:
        proc = subprocess.Popen(
            ["snapfold-solve"],
            stdin=subprocess.PIPE,
            stdout=out,  # a file, not a pipe: a large result cannot block the process
            stderr=subprocess.PIPE,
            text=True,
            env={**os.environ, "SOLVER_MEMORY_BYTES": str(int((SOLVE_MEMORY_MB - 768) * 1024 * 1024))},
        )
        proc.stdin.write(json.dumps(inp))
        proc.stdin.close()
        error = None
        threads = os.cpu_count()
        for line in proc.stderr:
            try:
                msg = json.loads(line)
            except ValueError:
                continue
            if "error" in msg:
                error = msg["error"]
            elif key:
                progress_store[key] = {**msg, "threads": threads, "at": time.time()}
        proc.wait()
        if proc.returncode != 0:
            return {"error": error or f"The solver stopped unexpectedly (exit {proc.returncode})."}
        out.seek(0)
        return {"result": json.loads(out.read())}


# scaledown_window: an idle container is billed like a busy one, and 16 cores
# idling for Modal's default 60s cost ~4x a short solve. 10s keeps a container
# warm for a quick re-solve without paying a minute for it.
@app.function(image=solver_image, cpu=SOLVE_CPU, memory=SOLVE_MEMORY_MB, timeout=SOLVE_TIMEOUT_S, scaledown_window=10)
def solve(inp: dict) -> dict:
    return _run_cli(inp, modal.current_function_call_id())


@app.function(image=web_image, secrets=[modal.Secret.from_name("snapfold-solver-auth")])
@modal.concurrent(max_inputs=50)
@modal.asgi_app()
def api():
    import hmac

    from fastapi import Depends, FastAPI, HTTPException, Request

    web = FastAPI()
    token = os.environ["SOLVER_TOKEN"]

    def auth(request: Request):
        got = request.headers.get("authorization", "")
        if not hmac.compare_digest(got, f"Bearer {token}"):
            raise HTTPException(status_code=401, detail="Not authorised.")

    @web.post("/solve", dependencies=[Depends(auth)])
    async def start(body: dict):
        inp = body.get("input")
        if not isinstance(inp, dict):
            raise HTTPException(status_code=400, detail="Missing input.")
        call = await solve.spawn.aio(inp)
        # Whatever the caller wants back with the result (Vercel: the account,
        # the hand, the spot). Returned by /status, never read here.
        await progress_store.put.aio(f"meta:{call.object_id}", body.get("meta"))
        return {"callId": call.object_id}

    @web.get("/status", dependencies=[Depends(auth)])
    async def status(id: str):
        if not await progress_store.contains.aio(f"meta:{id}"):
            raise HTTPException(status_code=404, detail="No solve with that id.")
        meta = await progress_store.get.aio(f"meta:{id}")
        if await progress_store.contains.aio(f"cancelled:{id}"):
            return {"state": "cancelled", "meta": meta}
        call = modal.FunctionCall.from_id(id)
        try:
            out = await call.get.aio(timeout=0)
        except TimeoutError:
            progress = await progress_store.get.aio(id)
            return {"state": "running", "meta": meta, **({"progress": progress} if progress else {})}
        except modal.exception.FunctionTimeoutError:
            return {"state": "failed", "meta": meta, "error": "The solve ran past its 15-minute limit and was stopped."}
        except Exception as e:  # noqa: BLE001 — reported, never hidden
            return {"state": "failed", "meta": meta, "error": f"The solver failed: {e}"}
        if "error" in out:
            return {"state": "failed", "meta": meta, "error": out["error"]}
        return {"state": "done", "meta": meta, "result": out["result"]}

    @web.post("/cancel", dependencies=[Depends(auth)])
    async def cancel(id: str):
        await progress_store.put.aio(f"cancelled:{id}", True)
        await modal.FunctionCall.from_id(id).cancel.aio()
        return {"state": "cancelled"}

    return web


@app.local_entrypoint()
def bench(spots_dir: str, cpus: str = "8,16,32", only: str = ""):
    """Times each spot at each core count, on Modal. Prints one JSON line per run."""
    core_price, gib_price = 0.0000131, 0.00000222
    files = sorted(pathlib.Path(spots_dir).glob("*.json"))
    if only:
        files = [f for f in files if f.stem in only.split(",")]
    for f in files:
        spot = json.loads(f.read_text())
        inp = spot.get("input", spot)
        for cpu in [int(c) for c in cpus.split(",")]:
            fn = solve.with_options(cpu=cpu)
            t0 = time.time()
            out = fn.remote(inp)
            wall = time.time() - t0
            r = out.get("result") or {}
            solve_s = (r.get("ms") or 0) / 1000
            cost = solve_s * (cpu * core_price + SOLVE_MEMORY_MB / 1024 * gib_price)
            print(json.dumps({
                "spot": f.stem, "cpu": cpu, "wall_s": round(wall, 1), "solve_s": round(solve_s, 1),
                "iterations": r.get("iterations"), "exploitability_bb": r.get("exploitability"),
                "memoryMB": r.get("memoryMB"), "cost_usd": round(cost, 4), "error": out.get("error"),
            }), flush=True)
