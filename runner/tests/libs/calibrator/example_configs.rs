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

//! A recalibration of each of the shipped examples, and of the simulators' fixtures, gets
//! past qrace-tuner's checks of its configs

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use qrace_control::qblox::HardwareConfig;
use qrace_runner::libs::calibrator::{
    CalibrationFiles, CalibrationHardware, CalibratorError, Cancellation, QraceTunerCalibrator,
    qrace_tuner::ErrorKind,
};
use qrace_runner::libs::config::device_parameters::RunnerConfig;
use qrace_runner::libs::config::hardware::load_hardware_config;

/// The files of one device's recalibration, from the repository's root
struct Device {
    runner_config: &'static str,
    seed: &'static str,
    hardware_config: &'static str,
    device_config: &'static str,
    spi_config: &'static str,
    node_config: &'static str,
}

const EXAMPLES: Device = Device {
    runner_config: "examples/runner_config.example.toml",
    seed: "examples/calibration.seed.example.toml",
    hardware_config: "examples/hardware-config.example.json",
    device_config: "examples/calib_device_config.example.toml",
    spi_config: "examples/spi_config.example.toml",
    node_config: "examples/node_config.example.toml",
};

/// A simulated device's configs, among the examples' and the tests'
const fn simulator(runner_config: &'static str, seed: &'static str) -> Device {
    Device {
        runner_config,
        seed,
        hardware_config: "tests/fixtures/dummy-hardware-config.json",
        device_config: "tests/fixtures/chip_calib_device_config.toml",
        spi_config: "tests/fixtures/dummy_spi_config.calib.toml",
        node_config: "tests/fixtures/chip_node_config.toml",
    }
}

/// The file of the path from the repository's root
fn root(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// An address of this machine that nothing answers at
fn closed_address() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    listener.local_addr().expect("an address").to_string()
}

/// Recalibrates on instruments that do not answer: whatever the configs get wrong is
/// refused before an instrument is reached
fn check(device: &Device) {
    let folder = tempfile::tempdir().unwrap();
    let seed_file = folder.path().join("seed.toml");
    std::fs::copy(root(device.seed), &seed_file).unwrap();
    let runner_config = RunnerConfig::from_toml(&root(device.runner_config), &seed_file).unwrap();
    let document = load_hardware_config(&root(device.hardware_config)).unwrap();
    let hardware_config = HardwareConfig::from_json(&document.to_string()).unwrap();
    let calibrator = QraceTunerCalibrator::new(CalibrationFiles {
        seed_file,
        device_config: root(device.device_config),
        spi_config: root(device.spi_config),
        node_config: root(device.node_config),
    })
    .unwrap();
    let address = closed_address();
    let clusters: BTreeMap<String, String> = document["hardware_description"]
        .as_object()
        .expect("instruments")
        .keys()
        .map(|name| (name.clone(), address.clone()))
        .collect();
    let rack = format!("socket://{address}");

    let hardware = CalibrationHardware {
        runner_config: &runner_config,
        hardware_config: &hardware_config,
        clusters: &clusters,
        spi_port: Some(&rack),
        data_dir: folder.path(),
        timeout: Some(Duration::from_secs(1)),
    };
    let error = calibrator
        .recalibrate(&hardware, None, &Cancellation::default(), &mut |_| {})
        .expect_err("nothing answers");

    let CalibratorError::Tuner(error) = error else {
        panic!("{}: {error}", device.runner_config);
    };
    assert_ne!(
        error.kind,
        ErrorKind::InvalidInput,
        "{}: {error}",
        device.runner_config
    );
}

#[test]
fn the_examples_get_past_the_config_checks() {
    check(&EXAMPLES);
}

#[test]
fn the_simulators_fixtures_get_past_the_config_checks() {
    check(&simulator(
        "tests/fixtures/runner_config.toml",
        "tests/fixtures/dummy_system.seed.toml",
    ));
    check(&simulator(
        "tests/fixtures/runner_config.simq1.toml",
        "tests/fixtures/sim_1q.seed.toml",
    ));
    check(&simulator(
        "tests/fixtures/runner_config.simq2.toml",
        "tests/fixtures/sim_2q.seed.toml",
    ));
}
