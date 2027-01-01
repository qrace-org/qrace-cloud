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

//! qrace-tuner's recalibration of the simulated chip on the executor's twin, gate-level
//! jobs on what it finds, and a recipe and its cancellation after it. The full recalibration takes long, more so unoptimised:
//!
//! ```sh
//! cargo test --release executor::recalibration -- --ignored
//! ```

use std::collections::BTreeSet;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use qrace_runner::libs::config::Calibrator;
use qrace_runner::libs::executor::{Cancellation, ElementResult, NodeStatus, QraceControlExecutor};

use crate::utils::executor::{BELL_STATE, check_shares, chip_options, fixture, on_large_stack};

#[test]
#[ignore = "a full recalibration, which takes long: run it with --ignored"]
fn qrace_tuner_calibrates_the_chip_from_rough_guesses() {
    on_large_stack(|| {
        // from the device config's guesses, each frequency 0.5 to 1.3 MHz off, through
        // every qubit's node and the CZ's, parking the coupler
        let folder = tempfile::tempdir().unwrap();
        let seed_file = folder.path().join("sim_2q.rough.seed.toml");
        std::fs::copy(fixture("sim_2q.rough.seed.toml"), &seed_file).unwrap();
        let options = chip_options(folder.path(), &seed_file, None, Calibrator::QraceTuner);
        let chip = options.runner_config.simulator.clone().unwrap().chip;
        let mut executor = QraceControlExecutor::new(options).unwrap();

        let mut steps_without_chart = BTreeSet::new();
        let calibration = executor
            .recalibrate(None, &Cancellation::default(), &mut |update| {
                let Some(found) = update.found else { return };
                let has_chart =
                    |result: &ElementResult| result.sweep.is_some() || result.shots.is_some();
                if !found.results.iter().all(has_chart) {
                    steps_without_chart.insert(update.nodes[found.place].name.clone());
                }
            })
            .unwrap()
            .expect("a calibration");
        assert_eq!(steps_without_chart, BTreeSet::new());
        executor.keep_calibration(&calibration).unwrap();

        for qubit in &calibration.qubits {
            let name = format!("q{}", qubit.id.unwrap());
            let found = qubit.frequency.as_ref().unwrap().value;
            let truth = chip.qubits[&name].frequency;
            assert!(
                (found - truth).abs() <= 60e3,
                "{name}: {found}, not {truth}"
            );
        }
        assert_eq!(calibration.qubits.len(), 2);
        let couplers = calibration.couplers.as_ref().unwrap();
        assert_eq!(couplers.len(), 1);
        assert_eq!(couplers[0].full_name.as_deref(), Some("q12_q13"));
        assert!(
            couplers[0]
                .cz_pulse_duration_constant
                .as_ref()
                .unwrap()
                .value
                > 0.0
        );
        for (body, expected) in [
            ("x $0;", &[("10", 1.0)][..]),
            ("x $1;", &[("01", 1.0)]),
            ("sx $0;\nsx $0;\nx $1;", &[("11", 1.0)]),
            (BELL_STATE, &[("00", 0.5), ("11", 0.5)]),
        ] {
            check_shares(&executor, body, expected, 0.1);
        }
        assert!(
            folder
                .path()
                .join("sim_2q.rough.seed.qrace-tuner.json")
                .exists()
        );
        check_a_recipe_and_a_cancellation(&mut executor, folder.path());
    });
}

#[test]
fn a_recipe_is_refused_before_a_full_recalibration() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let seed_file = folder.path().join("sim_2q.rough.seed.toml");
        std::fs::copy(fixture("sim_2q.rough.seed.toml"), &seed_file).unwrap();
        let seed = std::fs::read_to_string(&seed_file).unwrap();
        let options = chip_options(folder.path(), &seed_file, None, Calibrator::QraceTuner);
        let mut executor = QraceControlExecutor::new(options).unwrap();
        let node = "resonator_spectroscopy".to_owned();

        let error = executor
            .recalibrate(
                Some(std::slice::from_ref(&node)),
                &Cancellation::default(),
                &mut |_| {},
            )
            .unwrap_err();

        assert!(
            error
                .to_string()
                .contains("a recipe needs a full recalibration first"),
            "{error}"
        );
        assert_eq!(std::fs::read_to_string(&seed_file).unwrap(), seed);
    });
}

/// After a full recalibration: a recipe runs its node alone, and a cancellation stops the
/// tuner and keeps nothing
fn check_a_recipe_and_a_cancellation(
    executor: &mut QraceControlExecutor,
    folder: &std::path::Path,
) {
    let seed_file = folder.join("sim_2q.rough.seed.toml");
    let results = folder.join("sim_2q.rough.seed.qrace-tuner.json");
    let (seed, kept) = (
        std::fs::read_to_string(&seed_file).unwrap(),
        std::fs::read_to_string(&results).unwrap(),
    );
    let node = "resonator_spectroscopy".to_owned();

    let mut statuses = Vec::new();
    let found = executor
        .recalibrate(
            Some(std::slice::from_ref(&node)),
            &Cancellation::default(),
            &mut |update| {
                statuses.push(update.nodes[0].status);
            },
        )
        .unwrap();
    // the node run 50 times over takes far longer than it is left to
    let many = vec![node; 50];
    let cancellation = Cancellation::default();
    let error = cancel_after_a_second(&cancellation, || {
        executor.recalibrate(Some(&many), &cancellation, &mut |_| {})
    })
    .unwrap_err();

    assert!(found.is_some());
    let expected = [
        NodeStatus::Scheduled,
        NodeStatus::Started,
        NodeStatus::Finished,
    ];
    assert_eq!(statuses, expected);
    assert_eq!(error.to_string(), "the recalibration was cancelled");
    // nothing is kept until the caller says so
    assert_eq!(std::fs::read_to_string(&results).unwrap(), kept);
    assert_eq!(std::fs::read_to_string(&seed_file).unwrap(), seed);
}

/// Runs `work`, asking it from another thread to stop from a second in
fn cancel_after_a_second<T>(cancellation: &Cancellation, work: impl FnOnce() -> T) -> T {
    let (done, is_done) = mpsc::channel::<()>();
    let asked = cancellation.clone();
    let asking = std::thread::spawn(move || {
        let mut wait = Duration::from_secs(1);
        while is_done.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
            asked.request();
            wait = Duration::from_millis(100);
        }
    });
    let outcome = work();
    drop(done);
    asking.join().expect("the asking thread");
    outcome
}
