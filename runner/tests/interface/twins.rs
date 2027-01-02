// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! A digital twin made from the files of a device: the two simulated transmons taken for a real chip, whose
//! true values the twin must come close to with its calibration alone

use std::path::{Path, PathBuf};
use std::process::Command;

use qrace_runner::cli::twin::write_files;
use qrace_runner::libs::config::device_parameters::{Device, RunnerConfig};
use qrace_runner::libs::config::{Calibrator, DeviceSettings, read_device_settings};
use qrace_runner::libs::executor::QraceControlExecutor;
use serde_json::{Value, json};

use crate::utils::executor::*;
use crate::utils::settings::*;

/// The settings of the two transmons as a real device, `loke`, with these instruments
fn write_real(folder: &Path, instruments: &str) -> DeviceSettings {
    let mut config = load_toml(&fixture("runner_config.simq2.toml"));
    config["general_config"]["name"] = json!("loke");
    config["general_config"]["simulator"] = json!(false);
    config.as_object_mut().unwrap().remove("simulator");
    save_toml(&folder.join("loke.toml"), &config);
    std::fs::write(folder.join("loke.yml"), instruments).unwrap();
    let mut environment = test_environment(folder);
    for (name, file) in [
        ("CONFIG", folder.join("loke.toml")),
        ("INSTRUMENTS_FILE", folder.join("loke.yml")),
        ("CALIBRATION_SEED", fixture("sim_2q.seed.toml")),
        (
            "CALIBRATION_DEVICE_CONFIG_FILE",
            fixture("chip_calib_device_config.toml"),
        ),
    ] {
        let file = file.display().to_string();
        environment.insert(format!("QRACE_RUNNER_{name}"), file);
    }
    read_device_settings(&folder.join("none.env"), &context(folder, environment)).unwrap()
}

/// The fixture's instruments as those of a laboratory
fn list_real_instruments() -> String {
    let dummies = std::fs::read_to_string(fixture("dummy-instruments.yml")).unwrap();
    dummies.replace("is_dummy: true", "is_dummy: false")
}

/// Makes the twin in a folder, which is returned
fn make_twin(folder: &Path) -> PathBuf {
    let twin = folder.join("twin");
    std::fs::create_dir(&twin).unwrap();
    write_files(
        "loke_twin",
        &write_real(folder, &list_real_instruments()),
        &twin,
    )
    .unwrap();
    twin
}

#[test]
fn a_twin_has_the_chip_that_the_calibration_knows() {
    let folder = tempfile::tempdir().unwrap();

    let twin = make_twin(folder.path());

    let seed = twin.join("calibration.seed.toml");
    let config = RunnerConfig::from_toml(&twin.join("runner_config.toml"), &seed).unwrap();
    let device = serde_json::to_value(Device::from_config(&config).unwrap()).unwrap();
    assert_eq!(device["name"], "loke_twin");
    assert_eq!(device["twin_of"], "loke");
    assert_eq!(device["is_simulator"], true);
    let chip = serde_json::to_value(config.simulator.unwrap().chip).unwrap();
    let truth = &load_toml(&fixture("runner_config.simq2.toml"))["simulator"]["chip"];
    for (path, tolerance) in [
        ("/qubits/q12/frequency", 1e-4),
        ("/qubits/q12/rabi_frequency", 0.01),
        ("/qubits/q12/anharmonicity", 0.05),
        ("/qubits/q13/frequency", 1e-4),
        ("/qubits/q13/rabi_frequency", 0.02),
        ("/resonators/q12/frequency", 1e-4),
        ("/resonators/q13/frequency", 1e-4),
    ] {
        let read = |chip: &Value| chip.pointer(path).unwrap().as_f64().unwrap();
        let ratio = read(&chip) / read(truth);
        assert!((ratio - 1.0).abs() < tolerance, "{path}: {ratio}");
    }
    let text = std::fs::read_to_string(twin.join("runner_config.toml")).unwrap();
    assert!(text.contains("t1 = 5e-5  # an example"), "{text}");
    // the tuner only starts from it
    let anharmonicity = text
        .lines()
        .find(|line| line.starts_with("anharmonicity = -2"));
    assert!(anharmonicity.unwrap().contains("# an example"), "{text}");
}

#[test]
fn a_twin_turns_as_far_behind_the_attenuation_of_the_real_wiring() {
    let folder = tempfile::tempdir().unwrap();
    let mut real = write_real(folder.path(), &list_real_instruments());
    let text = std::fs::read_to_string(&real.hardware_config_file).unwrap();
    let mut hardware: Value = serde_json::from_str(&text).unwrap();
    hardware["hardware_options"]["output_att"] = json!({"q12:mw-q12.01": 20});
    real.hardware_config_file = folder.path().join("attenuated.json");
    std::fs::write(&real.hardware_config_file, hardware.to_string()).unwrap();

    write_files("loke_twin", &real, folder.path()).unwrap();

    let twin = load_toml(&folder.path().join("runner_config.toml"));
    let truth = load_toml(&fixture("runner_config.simq2.toml"));
    let path = "/simulator/chip/qubits/q12/rabi_frequency";
    let read = |config: &Value| config.pointer(path).unwrap().as_f64().unwrap();
    let ratio = read(&twin) / read(&truth);
    assert!((ratio - 10.0).abs() < 0.1, "{ratio}");
}

#[test]
fn a_pi_pulse_of_the_other_sign_turns_as_far() {
    let folder = tempfile::tempdir().unwrap();
    let mut real = write_real(folder.path(), &list_real_instruments());
    let seed = std::fs::read_to_string(&real.calibration_seed).unwrap();
    let (positive, negative) = ("pi_pulse_amplitude = 0.35", "pi_pulse_amplitude = -0.35");
    real.calibration_seed = folder.path().join("negative.seed.toml");
    std::fs::write(&real.calibration_seed, seed.replace(positive, negative)).unwrap();

    write_files("loke_twin", &real, folder.path()).unwrap();

    let twin = load_toml(&folder.path().join("runner_config.toml"));
    let path = "/simulator/chip/qubits/q12/rabi_frequency";
    let rabi_frequency = twin.pointer(path).unwrap().as_f64().unwrap();
    assert!(
        (rabi_frequency / 1.62e8 - 1.0).abs() < 0.01,
        "{rabi_frequency}"
    );
}

#[test]
fn a_twin_runs_the_gates_that_the_real_chip_is_calibrated_for() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let twin = make_twin(folder.path());
        let seed = twin.join("calibration.seed.toml");
        let mut options = chip_options(folder.path(), &seed, None, Calibrator::None);
        let config = twin.join("runner_config.toml");
        options.runner_config = RunnerConfig::from_toml(&config, &seed).unwrap();
        options.instruments_file = twin.join("instruments.yml");
        options.hardware_config_file = twin.join("hardware-config.json");

        let executor = QraceControlExecutor::new(options).unwrap();

        assert!(executor.is_simulated());
        check_shares(&executor, "x $0;", &[("10", 1.0)], 0.15);
    });
}

#[test]
fn a_twin_of_a_file_that_is_not_there_is_not_made_of_the_environment() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("lok.env");

    let output = Command::new(env!("CARGO_BIN_EXE_qrace-runner"))
        .args(["provision", "loke_twin", "--twin-of"])
        .arg(&missing)
        .arg("--folder")
        .arg(folder.path())
        .output()
        .unwrap();

    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    let reason = format!("cannot read {}", missing.display());
    assert!(error.contains(&reason), "{error}");
}

#[test]
fn a_twin_is_of_one_cluster_and_of_no_simulated_device() {
    let folder = tempfile::tempdir().unwrap();
    let second = "\nclusterB:\n  instrument_type: Cluster\n  ip_address: 192.0.2.142\n";
    let instruments = list_real_instruments() + second;
    let two_clusters = write_real(folder.path(), &instruments);
    let mut simulated = two_clusters.clone();
    simulated.config = fixture("runner_config.simq2.toml");

    for (real, reason) in [
        (two_clusters, "one cluster"),
        (simulated, "simulated itself"),
    ] {
        let error = write_files("loke_twin", &real, folder.path()).unwrap_err();

        assert!(error.contains(reason), "{error}");
    }
}
