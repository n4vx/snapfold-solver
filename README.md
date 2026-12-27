# snapfold-solver

The postflop poker solver behind [Snapfold](https://snapf0ld.app), a free hand-history
lab for small-stakes players. Pick a heads-up decision from one of your hands, and this
solves it: how an equilibrium strategy plays your exact hand there, and what your
choice gave up.

It is a thin wrapper, JSON in and JSON out, around
**[postflop-solver](https://github.com/b-inary/postflop-solver) by b-inary**, in
**[mattallty's maintained fork](https://github.com/mattallty/postflop-solver)**. All the
solving (exact Discounted CFR, no card or bet abstraction) is theirs. This repository is
the source of the build Snapfold runs, published because the compiled solver is sent to
Snapfold visitors' browsers and the engine is AGPL.

**Matches Snapfold v2.31** (27 December 2026). The browser builds served by the site
were built from this exact source.

## What is here

| Path | What it is |
|---|---|
| `solver/src/lib.rs` | The wrapper: `SolverInput` JSON → game tree → solve → the decision as `SolverResult` JSON. WebAssembly entry points. |
| `solver/src/solve.rs` | Native command-line solver (input on stdin, result on stdout, progress on stderr). The hosted solver runs this. |
| `solver/src/bench.rs`, `solver/bench/` | Benchmarks and two sample spots. |
| `scripts/build-solver.sh` | Builds both WebAssembly versions into `public/solver/`. |
| `modal/solver_app.py` | The hosted version on [Modal](https://modal.com): builds the native solver in the cloud and serves it over a small authenticated HTTP API. |

The JSON contract is documented in the comments at the top of `solver/src/lib.rs`
(Snapfold's TypeScript side mirrors it).

Spots start at the flop, or at the turn or river (`turn` / `river` in the input) when a
pot only became heads-up there. The tree is built from the input's bet sizes; the line
in the input is replayed to the decision being reviewed. EVs are in big blinds, chip EV.

## Building

Tool versions used for the published build:

| Tool | Version |
|---|---|
| Rust stable | 1.100.1 (2026-11-25) |
| Rust nightly | 1.103.0-nightly (1e69bab43 2026-12-19), with `rust-src` |
| wasm-pack | 0.15.2 |
| target | `wasm32-unknown-unknown` |

```sh
rustup toolchain install stable nightly
rustup component add rust-src --toolchain nightly
rustup target add wasm32-unknown-unknown --toolchain stable
rustup target add wasm32-unknown-unknown --toolchain nightly
cargo install wasm-pack --version 0.15.2

bash scripts/build-solver.sh        # both versions into public/solver/{st,mt}
bash scripts/build-solver.sh st     # just the single-threaded one
```

- `public/solver/st/` is single-threaded and runs in any modern browser.
- `public/solver/mt/` is multithreaded (wasm-bindgen-rayon, a pool of Web Workers). It
  needs a cross-origin-isolated page, and nightly Rust, because the standard library is
  rebuilt with atomics. The script also patches one import in the generated
  `workerHelpers.js` so the files work when served as plain static files.

Native command-line solver:

```sh
cd solver
cargo build --release --bin solve --features native-threads
echo '<SolverInput JSON>' | ./target/release/solve
```

Hosted version: `modal deploy modal/solver_app.py`, with a Modal Secret named
`snapfold-solver-auth` that holds `SOLVER_TOKEN`. Every request must carry that token.

## Licence

AGPL-3.0-or-later (see `LICENSE`), like the engine it links. Third-party notices,
including every bundled Rust library and its licence, are in `THIRD_PARTY_NOTICES.md`.

## Credits

- **b-inary**, for postflop-solver.
- **mattallty**, for maintaining it in 2026.

When Snapfold itself is open-sourced, this code will live in its repository under
`solver/`, and this repository will be archived with a pointer there.
