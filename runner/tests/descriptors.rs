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

//! The executor releases its file descriptors; the test counts the process's, and so has its
//! process to itself

#[allow(dead_code)]
mod utils;

use std::time::Duration;

use qrace_runner::libs::config::Calibrator;
use qrace_runner::libs::executor::QraceControlExecutor;
use utils::executor::{chip_options, fixture};

#[test]
fn executors_leave_no_file_descriptors_of_their_clusters_open() {
    let folder = tempfile::tempdir().unwrap();
    let count = || std::fs::read_dir("/dev/fd").unwrap().count();
    let make = || {
        let seed_file = fixture("sim_2q.seed.toml");
        let options = chip_options(folder.path(), &seed_file, None, Calibrator::None);
        drop(QraceControlExecutor::new(options).unwrap());
        // the twin's threads close their ends once theirs are
        std::thread::sleep(Duration::from_millis(500));
    };
    make();
    let open = count();

    make();
    make();

    assert_eq!(count(), open);
}
