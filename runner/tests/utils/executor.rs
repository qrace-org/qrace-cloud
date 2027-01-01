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

//! What the tests of the executor share: the simulated chip's executor, and a thread with the
//! stack circuits need

use std::path::Path;

use qrace_runner::libs::calibrator::CalibrationFiles;
use qrace_runner::libs::circuits::{QasmCircuit, STACK_SIZE};
use qrace_runner::libs::config::Calibrator;
use qrace_runner::libs::config::device_parameters::{DeviceCalibration, RunnerConfig};
use qrace_runner::libs::executor::{
    Cancellation, ExecutorError, ExecutorOptions, ExperimentLogger, QraceControlExecutor, Timeouts,
    create_experiment_folder,
};
use qrace_runner::libs::results::{Dataset, NativeConfig, apply_linear_discriminator};
use serde_json::json;

pub use super::circuits::{fixture, get_qasm, load_toml, save_toml};

pub const BELL_STATE: &str = "h $0;\nh $1;\ncz $0, $1;\nh $1;";
pub const SHOTS: u64 = 1000;

/// Runs the test on a thread with the stack that compiling circuits needs
pub fn on_large_stack(test: impl FnOnce() + Send) {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, test)
            .expect("a thread")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    });
}

/// The options of an executor of the simulated chip device
pub fn chip_options(
    folder: &Path,
    seed_file: &Path,
    phase_direction: Option<&str>,
    calibrator: Calibrator,
) -> ExecutorOptions {
    let mut settings = load_toml(&fixture("runner_config.simq2.toml"));
    if let Some(direction) = phase_direction {
        settings["device_config"]["phase_directions"] = json!({"q12": direction, "q13": direction});
        for name in ["q12", "q13"] {
            settings["simulator"]["chip"]["qubits"][name]["phase_direction"] = json!(direction);
        }
    }
    let runner_config_file = folder.join("runner_config.toml");
    save_toml(&runner_config_file, &settings);
    ExecutorOptions {
        hardware_config_file: fixture("dummy-hardware-config.json"),
        instruments_file: fixture("dummy-instruments.yml"),
        runner_config: RunnerConfig::from_toml(&runner_config_file, seed_file)
            .expect("a runner config"),
        data_dir: folder.join("data"),
        calibration: CalibrationFiles {
            seed_file: seed_file.to_path_buf(),
            device_config: fixture("chip_calib_device_config.toml"),
            spi_config: fixture("dummy_spi_config.calib.toml"),
            node_config: fixture("chip_node_config.toml"),
        },
        calibrator,
        timeouts: Timeouts::default(),
    }
}

/// The executor of the simulated chip device, calibrated by the 2-qubit seed
pub fn chip_executor(folder: &Path) -> QraceControlExecutor {
    let seed_file = folder.join("seed.toml");
    std::fs::copy(fixture("sim_2q.seed.toml"), &seed_file).expect("a seed");
    QraceControlExecutor::new(chip_options(folder, &seed_file, None, Calibrator::None))
        .expect("an executor")
}

/// The logger of a new experiment's folder
pub fn logger(executor: &QraceControlExecutor) -> ExperimentLogger {
    let (tuid, _) = create_experiment_folder(executor.data_dir()).expect("a folder");
    ExperimentLogger::new(executor.data_dir(), &tuid).expect("a logger")
}

/// Compiles and runs the circuit, and gets its duration and IQ points
pub fn run(
    executor: &QraceControlExecutor,
    body: &str,
    num_clbits: u64,
    meas_return: &str,
    shots: u64,
) -> Result<(f64, Dataset), ExecutorError> {
    let native_config = NativeConfig::from_measurement_settings(1, meas_return, shots)?;
    run_as(executor, body, num_clbits, &native_config)
}

/// Compiles and runs the circuit, and gets its duration and what it measured
pub fn run_as(
    executor: &QraceControlExecutor,
    body: &str,
    num_clbits: u64,
    native_config: &NativeConfig,
) -> Result<(f64, Dataset), ExecutorError> {
    let circuit = QasmCircuit::new("test", get_qasm(body, num_clbits), Some(num_clbits));
    let experiments = executor.to_circuit_experiments(&[circuit], native_config)?;
    let dataset = executor.run_native(
        &experiments[0],
        native_config,
        &logger(executor),
        &Cancellation::default(),
    )?;
    Ok((experiments[0].duration, dataset))
}

/// Runs a circuit on the simulated chip device, each shot discriminated as the
/// calibration's LDA does, and gets the share of each outcome, q12's bit first
pub fn outcome_shares(executor: &QraceControlExecutor, body: &str) -> [(&'static str, f64); 4] {
    let body = format!("{body}\nc[0] = measure $0;\nc[1] = measure $1;");
    let (_, dataset) = run(executor, &body, 2, "single", SHOTS).expect("a run");
    let calibration =
        DeviceCalibration::from_config(executor.runner_config()).expect("a calibration");
    let bits: Vec<Vec<u8>> = [(0, 12), (1, 13)]
        .iter()
        .map(|(channel, qubit)| {
            apply_linear_discriminator(&calibration, *qubit, dataset[channel].get_values())
                .expect("states")
        })
        .collect();
    ["00", "01", "10", "11"].map(|outcome| {
        let count = bits[0]
            .iter()
            .zip(&bits[1])
            .filter(|(first, second)| format!("{first}{second}") == outcome)
            .count();
        (outcome, count as f64 / SHOTS as f64)
    })
}

/// Checks the outcomes' shares are the expected ones, those not named being none
pub fn check_shares(
    executor: &QraceControlExecutor,
    body: &str,
    expected: &[(&str, f64)],
    tolerance: f64,
) {
    for (outcome, share) in outcome_shares(executor, body) {
        let expected = expected
            .iter()
            .find(|(name, _)| *name == outcome)
            .map_or(0.0, |(_, share)| *share);
        assert!(
            (share - expected).abs() <= tolerance,
            "{body}: {outcome} has a share of {share}, not {expected}"
        );
    }
}
