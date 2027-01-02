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

//! A job's preprocessing and run through the executor

use std::path::Path;
use std::time::Duration;

use qrace_runner::libs::calibrator::CalibrationFiles;
use qrace_runner::libs::circuits::{CircuitJobParams, QasmCircuit};
use qrace_runner::libs::config::Calibrator;
use qrace_runner::libs::config::device_parameters::{DeviceCalibration, RunnerConfig};
use qrace_runner::libs::executor;
use qrace_runner::libs::executor::{
    Cancellation, ExecutorError, ExecutorOptions, QraceControlExecutor, Timeouts, UNEXPECTED_ERROR,
    get_expt_metadata_file, preprocess_circuits, run_job,
};
use qrace_runner::libs::results;
use qrace_runner::libs::results::{MeasLevel, get_job_result, read_job};

use crate::utils::executor::{chip_executor, fixture, get_qasm, logger, on_large_stack};
use crate::utils::settings;

/// The runner config of the fixtures, with its seed calibration
fn runner_config() -> RunnerConfig {
    RunnerConfig::from_toml(&fixture("runner_config.toml"), &fixture("system.seed.toml"))
        .expect("a runner config")
}

/// The options of an executor of the test device
fn options(folder: &Path) -> ExecutorOptions {
    let root = settings::root();
    ExecutorOptions {
        hardware_config_file: fixture("dummy-hardware-config.json"),
        instruments_file: fixture("dummy-instruments.yml"),
        runner_config: runner_config(),
        data_dir: folder.to_path_buf(),
        calibration: CalibrationFiles {
            seed_file: fixture("system.seed.toml"),
            device_config: root.join("examples/calib_device_config.example.toml"),
            spi_config: fixture("dummy_spi_config.calib.toml"),
            node_config: root.join("examples/node_config.example.toml"),
        },
        calibrator: Calibrator::None,
        timeouts: Timeouts::default(),
    }
}

/// Why no executor is made of the options
fn refusal(options: ExecutorOptions) -> String {
    match QraceControlExecutor::new(options) {
        Ok(_) => panic!("the executor was made"),
        Err(error) => error.to_string(),
    }
}

/// The fixtures' real cluster, at a local port that nothing listens on in place of its
/// address, so that no instrument can be reached
fn real(folder: &Path) -> ExecutorOptions {
    let instruments = std::fs::read_to_string(fixture("real-instruments.yml")).unwrap();
    let file = folder.join("instruments.yml");
    std::fs::write(&file, instruments.replace("192.0.2.141", "\"127.0.0.1:1\"")).unwrap();
    ExecutorOptions {
        hardware_config_file: fixture("generic-hardware-config.json"),
        instruments_file: file,
        ..options(folder)
    }
}

#[test]
fn attempts_to_connect_to_real_hardware() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let mut options = real(folder.path());
        options.timeouts.cluster = Duration::from_millis(500);
        // a device with real clusters has no chip
        options.runner_config.simulator = None;
        assert!(options.runner_config.simulator.is_none());
        let executor = QraceControlExecutor::new(options).unwrap();
        assert_eq!(executor.cluster_addresses()["clusterA"], "127.0.0.1:1");

        let native_config =
            results::NativeConfig::from_measurement_settings(1, "single", 1).unwrap();
        let circuit = QasmCircuit::new("m", get_qasm("c[0] = measure $0;", 1), Some(1));
        let experiments = executor
            .to_circuit_experiments(&[circuit], &native_config)
            .unwrap();
        let error = executor
            .run_native(
                &experiments[0],
                &native_config,
                &logger(&executor),
                &Cancellation::default(),
            )
            .unwrap_err();

        assert!(matches!(error, ExecutorError::QraceControl(_)), "{error}");
        assert_eq!(error.failure_reason(), UNEXPECTED_ERROR);
    });
}

#[test]
fn a_dummy_cluster_without_a_chip_is_refused() {
    let folder = tempfile::tempdir().unwrap();

    let mut without_chip = options(folder.path());
    without_chip.runner_config.simulator = None;

    let error = refusal(without_chip);

    assert!(error.starts_with("clusterA is a dummy cluster"), "{error}");
    assert!(error.contains("simulator"), "{error}");
}

#[test]
fn a_chip_behind_a_real_cluster_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let options = real(folder.path());
    assert!(options.runner_config.simulator.is_some());

    let error = refusal(options);

    assert!(
        error.contains("dummy instruments, but clusterA is not one"),
        "{error}"
    );
}

#[test]
fn executors_of_two_instruments_files_are_built_one_after_another() {
    let folder = tempfile::tempdir().unwrap();
    let other = folder.path().join("instruments.yml");
    std::fs::copy(fixture("dummy-instruments.yml"), &other).unwrap();
    let first = QraceControlExecutor::new(options(folder.path())).unwrap();

    let second = QraceControlExecutor::new(ExecutorOptions {
        instruments_file: other,
        ..options(folder.path())
    })
    .unwrap();

    assert!(first.is_simulated() && second.is_simulated());
}

#[test]
fn executor_refuses_a_missing_calibrator_config() {
    let folder = tempfile::tempdir().unwrap();
    let mut options = options(folder.path());
    options.calibrator = Calibrator::QraceTuner;
    options.calibration.device_config = folder.path().join("x.toml");

    let error = refusal(options);

    assert!(error.starts_with("qrace-tuner's config "), "{error}");
    assert!(error.ends_with("x.toml not found"), "{error}");
}

#[test]
fn an_executor_without_a_calibrator_never_recalibrates() {
    let folder = tempfile::tempdir().unwrap();
    let mut executor = QraceControlExecutor::new(options(folder.path())).unwrap();

    assert!(
        executor
            .recalibrate(None, &Cancellation::default(), &mut |_| {})
            .unwrap()
            .is_none()
    );
    executor.close();
}

#[test]
fn executor_adds_frames_and_defcals_only_where_the_device_has_pulse_limits() {
    for is_pulse_limited in [true, false] {
        let folder = tempfile::tempdir().unwrap();
        let mut options = options(folder.path());
        options.runner_config = RunnerConfig::from_toml(
            &fixture("runner_config.toml"),
            &fixture("dummy_system.seed.toml"),
        )
        .unwrap();
        if !is_pulse_limited {
            options.runner_config.pulse_limits = None;
        }
        let executor = QraceControlExecutor::new(options).unwrap();
        let calibration = DeviceCalibration::from_config(executor.runner_config()).unwrap();

        let got = executor.add_pulse_calibration(calibration).unwrap();

        assert_eq!(
            got.frames.is_some_and(|frames| !frames.is_empty()),
            is_pulse_limited
        );
        assert_eq!(
            got.defcals.is_some_and(|defcals| !defcals.is_empty()),
            is_pulse_limited
        );
    }
}

/// The parameters of a job of two circuits of the statements
fn params(body: &str) -> CircuitJobParams {
    serde_json::from_value(serde_json::json!({
        "circuits": [
            {"name": "bell", "qasm": get_qasm(body, 2), "num_clbits": 2},
            {"name": "bell", "qasm": get_qasm(body, 2), "num_clbits": 2},
        ],
        "shots": 100,
    }))
    .expect("a job's params")
}

#[test]
fn a_preprocessed_job_runs_to_its_results_file() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let executor = chip_executor(folder.path());
        let jobs = folder.path().join("preprocessed");
        std::fs::create_dir(&jobs).unwrap();
        let body = "x $0;\nc[0] = measure $0;\nc[1] = measure $1;";

        let (duration, metadata) =
            preprocess_circuits(&executor, &params(body), "job", &jobs, None, None).unwrap();
        assert_eq!(metadata, get_expt_metadata_file("job", &jobs));
        assert!(
            (duration - 2.0 * 100.0 * 503e-6).abs() < 0.001,
            "{duration}"
        );

        let file = run_job(&executor, "job", &jobs, &Cancellation::default(), None).unwrap();

        assert!(!metadata.exists(), "the metadata is deleted");
        let job = read_job(&file).unwrap();
        assert_eq!(job.job_id, "job");
        assert_eq!(job.meas_level, MeasLevel::Discriminated);
        assert_eq!(job.shots, 100);
        assert_eq!(job.results.keys().collect::<Vec<_>>(), ["bell~1", "bell~2"]);
        let calibration = DeviceCalibration::from_config(executor.runner_config()).unwrap();
        let result = get_job_result(&job, Some(&calibration)).unwrap();
        assert_eq!(result.shots, 100);
        let log = std::fs::read_to_string(file.with_file_name("log.txt")).unwrap();
        for line in [
            " ▪ INFO ▪ Preprocessing gate-level job for tuid: ",
            " ▪ INFO ▪ Compiled 2 circuits.",
            " ▪ INFO ▪ Starting job: ",
            " ▪ INFO ▪ Program of bell~2:\n",
            " ▪ INFO ▪ Completed job with tuid ",
        ] {
            assert!(log.contains(line), "{line:?} is not in {log}");
        }
    });
}

#[test]
fn a_cancelled_job_stops_the_clusters_and_keeps_no_results() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let executor = chip_executor(folder.path());
        let jobs = folder.path().join("preprocessed");
        std::fs::create_dir(&jobs).unwrap();
        let params = params("x $0;\nc[0] = measure $0;\nc[1] = measure $1;");
        preprocess_circuits(&executor, &params, "job", &jobs, None, None).unwrap();
        let cancellation = Cancellation::default();
        cancellation.request();

        let native_config =
            results::NativeConfig::from_measurement_settings(1, "single", 100).unwrap();
        let experiments = executor
            .to_circuit_experiments(&params.circuits, &native_config)
            .unwrap();
        let logger = logger(&executor);
        let stopped = executor.run_native(&experiments[0], &native_config, &logger, &cancellation);
        let cancelled = run_job(&executor, "job", &jobs, &cancellation, None);

        let stopped = stopped.unwrap_err().to_string();
        assert!(stopped.contains("the run was stopped"), "{stopped}");
        let cancelled = cancelled.unwrap_err().to_string();
        assert_eq!(cancelled, "the job was cancelled");
    });
}

#[test]
fn a_job_with_a_circuit_that_measures_nothing_is_refused_and_logged() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let executor = chip_executor(folder.path());

        let (tuid, experiment) = executor::create_experiment_folder(executor.data_dir()).unwrap();
        let error = preprocess_circuits(
            &executor,
            &params("x $0;"),
            "job",
            folder.path(),
            Some(tuid),
            None,
        )
        .unwrap_err();

        assert_eq!(
            error.failure_reason(),
            "circuits bell, bell measure no qubit"
        );
        let log = std::fs::read_to_string(experiment.join("log.txt")).unwrap();
        assert!(
            log.contains(" ▪ ERROR ▪ \nFailed job: job, tuid: "),
            "{log}"
        );
    });
}
