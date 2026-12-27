//! Native benchmark: `cargo run --release --bin bench -- spot.json [more.json…]`
//! (add `--features native-threads` for rayon). Solves each SolverInput file
//! exactly as the browser does and prints time, memory, iterations and
//! exploitability. Not shipped; the wasm build has no `main`.

use snapfold_solver::Solve;
use std::time::Instant;

fn main() {
    for path in std::env::args().skip(1) {
        let json = std::fs::read_to_string(&path).expect("read spot");
        let t0 = Instant::now();
        let mut s = Solve::new(&json).unwrap_or_else(|e| panic!("{path}: {e}"));
        let (full, comp) = s.memory_usage();
        let compressed = s.allocate(f64::MAX).unwrap();
        let t_build = t0.elapsed().as_secs_f64();
        while !s.run(10) {}
        let t_solve = t0.elapsed().as_secs_f64() - t_build;
        let r = s.result().unwrap_or_else(|e| panic!("{path}: {e}"));
        println!(
            "{path}: build {:.2}s solve {:.2}s, {} iterations, exploitability {:.4}bb (target {:.4}), mem f32 {:.0}MB / 16-bit {:.0}MB{}, node {} actions {:?}",
            t_build,
            t_solve,
            s.iterations(),
            s.exploitability_bb(),
            s.target_bb(),
            full as f64 / 1048576.0,
            comp as f64 / 1048576.0,
            if compressed { " (compressed)" } else { "" },
            r.node.player,
            r.node.actions.iter().map(|a| a.label.clone()).collect::<Vec<_>>(),
        );
    }
}
