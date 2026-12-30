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

//! The example configs, which provisioning installs, describe one device

use std::collections::BTreeSet;
use std::path::Path;

use qrace_runner::libs::config::device_parameters::{Device, DeviceCalibration, RunnerConfig};
use qrace_runner::libs::config::{Devices, SettingsContext};
use serde_json::{Map, Value};

use crate::utils::settings::{fixture, root};

#[test]
fn example_runner_config_and_seed_are_one_device() {
    let config = RunnerConfig::from_toml(
        &root().join("examples/runner_config.example.toml"),
        &root().join("examples/calibration.seed.example.toml"),
    )
    .unwrap();

    let device = Device::from_config(&config).unwrap();
    let calibration = DeviceCalibration::from_config(&config).unwrap();

    let qubits: Vec<String> = calibration
        .qubits
        .iter()
        .map(|qubit| format!("q{}", qubit.id.unwrap()))
        .collect();
    assert_eq!(qubits, device.qubit_ids);
    let couplers: BTreeSet<String> = calibration
        .couplers
        .iter()
        .flatten()
        .filter_map(|coupler| coupler.full_name.clone())
        .collect();
    let expected: BTreeSet<String> = config
        .device_config
        .coupling_dict
        .values()
        .map(|(first, second)| format!("{first}_{second}"))
        .collect();
    assert_eq!(couplers, expected);
}

#[test]
fn the_example_env_file_has_each_setting_with_its_default() {
    let folder = tempfile::tempdir().unwrap();
    let key = folder.path().join("private-runner-key.pem");
    std::fs::copy(fixture("private-runner-key.pem"), key).unwrap();
    let key = folder.path().join("public-cloud-key.pem");
    std::fs::copy(fixture("cloud_public_key.pem"), key).unwrap();
    let example = std::fs::read_to_string(root().join("examples/env.example")).unwrap();

    let defaults = read_settings(
        folder.path(),
        "QRACE_RUNNER_DEFAULT_PREFIX=default\nQRACE_RUNNER_JWT_SECRET=secret\n",
    );
    let settings = read_settings(folder.path(), &example);

    for (name, value) in &defaults {
        // the example's are for the reader to change
        if !["jwt_secret", "storage_root", "past_booking_days"].contains(&name.as_str()) {
            assert_eq!(settings.get(name), Some(value), "{name}");
        }
        let key = name.trim_end_matches("_name").to_uppercase();
        assert!(example.contains(&format!("QRACE_RUNNER_{key}=")), "{name}");
    }
}

/// The settings of the device that an env file with the text describes
fn read_settings(folder: &Path, text: &str) -> Map<String, Value> {
    let file = folder.join("runner.env");
    std::fs::write(&file, text).unwrap();
    let context = SettingsContext {
        environment: Default::default(),
        current_dir: folder.to_owned(),
        app_root: folder.to_owned(),
    };
    let devices = Devices::load(&[file], &context).unwrap();
    let settings = serde_json::to_value(devices.default_device()).unwrap();
    settings.as_object().unwrap().clone()
}
