// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Times the executor on the twin:
//!
//! ```sh
//! cargo build --release --example twin_perf
//! /usr/bin/time -l target/release/examples/twin_perf
//! ```

#[allow(dead_code)]
#[path = "../tests/utils/mod.rs"]
mod utils;

use std::time::Instant;

use qrace_runner::libs::config::Calibrator;
use qrace_runner::libs::executor::QraceControlExecutor;
use utils::executor::{BELL_STATE, chip_options, fixture, on_large_stack, run};

/// The runs whose median is reported, after the first
const RUNS: usize = 7;

/// Times the executor on the twin of a two qubit chip
fn main() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().expect("a folder");
        let seed_file = folder.path().join("seed.toml");
        std::fs::copy(fixture("sim_2q.seed.toml"), &seed_file).expect("a seed");
        let start = Instant::now();
        let options = chip_options(folder.path(), &seed_file, None, Calibrator::None);
        let executor = QraceControlExecutor::new(options).expect("an executor");
        println!("start: {:.1} ms", start.elapsed().as_secs_f64() * 1e3);

        let measured = "c[0] = measure $0;\nc[1] = measure $1;";
        let czs = "h $0;\nh $1;\n".to_owned() + &"cz $0, $1;\n".repeat(20);
        for (name, body) in [("bell", BELL_STATE), ("20 CZs", czs.as_str())] {
            let body = format!("{body}\n{measured}");
            let time = || {
                let start = Instant::now();
                run(&executor, &body, 2, "single", 1000).expect("a run");
                start.elapsed().as_secs_f64() * 1e3
            };
            let first = time();
            let mut times: Vec<f64> = (0..RUNS).map(|_| time()).collect();
            times.sort_by(f64::total_cmp);
            println!(
                "{name}: first {first:.1} ms, then a median of {:.1} ms",
                times[RUNS / 2]
            );
        }
    });
}
