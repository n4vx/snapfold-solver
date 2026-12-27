//! Native solver CLI, the one Modal runs (modal/solver_app.py).
//!
//!   stdin   one SolverInput (src/lib/solverTypes.ts) as JSON
//!   stdout  the SolverResult as JSON (`ms` included), and nothing else
//!   stderr  one JSON line per progress report:
//!             {"iteration":10,"exploitability":0.41,"target":0.05,"memoryMB":812}
//!           and, on failure, {"error":"<the sentence to show him>"}; exit 1.
//!
//! Same code as the browser build — `Solve` in lib.rs — so the two answers are
//! the same solve. Threads: every core rayon sees (build with
//! `--features native-threads`). The input's targetExploitability and
//! maxIterations are honoured as given; the spot builder sets them.
//!
//! Memory budget: SOLVER_MEMORY_BYTES (default 7 GiB), full precision when it
//! fits, 16-bit when only that fits, a refusal otherwise.

use snapfold_solver::Solve;
use std::io::{Read, Write};
use std::time::Instant;

fn fail(msg: &str) -> ! {
    eprintln!("{}", serde_json::json!({ "error": msg }));
    std::process::exit(1);
}

fn main() {
    let t0 = Instant::now();
    let mut json = String::new();
    if std::io::stdin().read_to_string(&mut json).is_err() {
        fail("The solver could not read the spot.");
    }
    let budget: f64 = std::env::var("SOLVER_MEMORY_BYTES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7.0 * 1024.0 * 1024.0 * 1024.0);

    let mut s = Solve::new(&json).unwrap_or_else(|e| fail(&e));
    let compressed = s.allocate(budget).unwrap_or_else(|e| fail(&e));
    let (full, comp) = s.memory_usage();
    let mem_mb = (if compressed { comp } else { full }) as f64 / 1048576.0;
    let target = s.target_bb();
    loop {
        let done = s.run(10);
        eprintln!(
            "{}",
            serde_json::json!({
                "iteration": s.iterations(),
                "exploitability": s.exploitability_bb(),
                "target": target,
                "memoryMB": mem_mb.round(),
            })
        );
        if done {
            break;
        }
    }
    let result = s.result().unwrap_or_else(|e| fail(&e));
    let mut v = serde_json::to_value(&result).unwrap();
    v["ms"] = serde_json::json!(t0.elapsed().as_millis() as u64);
    let out = serde_json::to_string(&v).unwrap();
    let mut stdout = std::io::stdout();
    stdout.write_all(out.as_bytes()).unwrap();
    stdout.flush().unwrap();
}
