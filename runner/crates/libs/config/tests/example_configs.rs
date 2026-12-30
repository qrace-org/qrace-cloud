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

mod common;

use std::collections::BTreeSet;

use common::root;
use qrace_backend_config::device_parameters::{BackendConfig, Device, DeviceCalibration};

#[test]
fn example_backend_config_and_seed_are_one_device() {
    let config = BackendConfig::from_toml(
        &root().join("examples/backend_config.example.toml"),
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
