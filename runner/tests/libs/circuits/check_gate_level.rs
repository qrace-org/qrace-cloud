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

//! The check of a device's configs for gate-level jobs; the `qrace-runner check-gate-level` command's
//! tests are in tests/interface

use qrace_runner::libs::circuits::gate_level::{Finding, check_configs};
use qrace_runner::libs::config::device_parameters::RunnerConfig;
use qrace_runner::libs::config::hardware::load_hardware_config;
use serde_json::{Value, json};

use crate::utils::circuits::{
    config_of, fixture, gate_level_seed, hardware_config, load_toml, save_toml,
};

/// Checks the test runner config with the seed, and the hardware config
fn check(seed: &Value, hardware: &Value) -> Vec<Finding> {
    check_configs(&config_of("runner_config.toml", seed), hardware).unwrap()
}

/// What was found of the subject
fn messages<'a>(findings: &'a [Finding], subject: &str) -> Vec<&'a str> {
    findings
        .iter()
        .filter(|finding| finding.subject == subject)
        .map(|finding| finding.message.as_str())
        .collect()
}

/// The runner config of the fixtures, with its seed calibration
fn seed_config() -> RunnerConfig {
    RunnerConfig::from_toml(
        &fixture("runner_config.toml"),
        &fixture("dummy_system.seed.toml"),
    )
    .unwrap()
}

/// The seed the gate-level tests run on has no errors, and its pair whose coupler has no
/// calibration is warned of, as it gets no cz
#[test]
fn configs_gate_level_jobs_run_on_have_no_errors() {
    let mut seed = gate_level_seed();
    let couplers = seed["calibration_config"]["coupler"]
        .as_array_mut()
        .unwrap();
    couplers.truncate(1);

    let findings = check(&seed, &hardware_config());

    assert_eq!(
        findings,
        [Finding {
            is_error: false,
            subject: "q12_q14".to_owned(),
            message: "has no calibration, so its qubits get no cz".to_owned(),
        }]
    );
}

/// A port and clock whose LO is more than an NCO's 500 MHz from its frequency, as the test
/// seed's q13 is from its drive's, is an error naming the LO to set
#[test]
fn lo_beyond_the_nco_from_the_frequency_names_the_lo_to_set() {
    let seed = load_toml(&fixture("dummy_system.seed.toml"));

    let findings = check(&seed, &hardware_config());

    assert_eq!(
        messages(&findings, "q13")[0],
        "the LO of q13:mw-q13.01 is 5306.0 MHz, so its NCO would be -628.9 MHz, \
         beyond ±500 MHz; set the LO within 500 MHz of its 4677.1 MHz"
    );
}

/// A coupler whose calibration has no CZ pulse, as an uncalibrated one, is an error, as the
/// SDK still offers cz on its qubits
#[test]
fn coupler_calibrated_with_no_cz_pulse_is_an_error() {
    let findings = check(&gate_level_seed(), &hardware_config());

    assert_eq!(
        messages(&findings, "q12_q14"),
        [
            "is calibrated with no CZ pulse, so the cz the SDK offers on its qubits only \
          shifts their phases"
        ]
    );
}

/// A value of `nan` counts as none, like one left out
#[test]
fn frequency_of_nan_is_an_error_like_a_missing_one() {
    let mut seed = gate_level_seed();
    let stand_in = -1.25;
    for section in ["qubit", "readout_resonator", "coupler"] {
        seed["calibration_config"][section][0]["frequency"] = json!(stand_in);
    }
    let folder = tempfile::tempdir().unwrap();
    let seed_file = folder.path().join("seed.toml");
    save_toml(&seed_file, &seed);
    // JSON, which the seed is built as, has no `nan`, so it is written into the TOML
    let text = std::fs::read_to_string(&seed_file).unwrap();
    std::fs::write(&seed_file, text.replace(&stand_in.to_string(), "nan")).unwrap();
    let config = RunnerConfig::from_toml(&fixture("runner_config.toml"), &seed_file).unwrap();

    let findings = check_configs(&config, &hardware_config()).unwrap();

    assert_eq!(
        messages(&findings, "q12"),
        [
            "has no frequency, which its X gates need",
            "has no resonator frequency, which its readout needs"
        ]
    );
    assert_eq!(
        messages(&findings, "q12_q13"),
        ["has no frequency, which its CZ is played at"]
    );
}

#[test]
fn qubit_without_its_lda_is_an_error() {
    let mut seed = gate_level_seed();
    seed["calibration_config"]["discriminators"]["lda"]["q12"]
        .as_object_mut()
        .unwrap()
        .remove("intercept");

    let findings = check(&seed, &hardware_config());

    assert_eq!(
        messages(&findings, "q12"),
        [
            "has no intercept in discriminators.lda.q12, so its counts (meas_level 2) cannot \
          be discriminated"
        ]
    );
}

/// Its compilation, which would only repeat it, is left out
#[test]
fn qubit_without_its_pi_pulse_amplitude_is_an_error_and_is_not_compiled() {
    let mut seed = gate_level_seed();
    let qubits = seed["calibration_config"]["qubit"].as_array_mut().unwrap();
    let qubit = qubits
        .iter_mut()
        .find(|qubit| qubit["id"] == "q12")
        .unwrap();
    qubit.as_object_mut().unwrap().remove("pi_pulse_amplitude");

    let findings = check(&seed, &hardware_config());

    assert_eq!(
        messages(&findings, "q12"),
        ["has no pi_pulse_amplitude, which its X gates need"]
    );
}

#[test]
fn port_the_hardware_config_lacks_does_not_compile() {
    let text = std::fs::read_to_string(fixture("dummy-hardware-config.json")).unwrap();
    let mut document: Value = serde_json::from_str(&text).unwrap();
    let graph = &mut document["connectivity"]["graph"];
    graph["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["id"] != "q12:mw");
    graph["links"]
        .as_array_mut()
        .unwrap()
        .retain(|link| link["source"] != "q12:mw" && link["target"] != "q12:mw");
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("hardware-config.json");
    std::fs::write(&file, serde_json::to_string(&document).unwrap()).unwrap();

    let findings = check(&gate_level_seed(), &load_hardware_config(&file).unwrap());

    let [message] = messages(&findings, "q12")[..] else {
        panic!("{findings:?}");
    };
    assert!(
        message.starts_with("does not compile on q12:mw-q12.01: "),
        "{message}"
    );
}

/// A device that sets no pulse limits refuses pulse-level jobs, which is no error of its
/// gate-level ones
#[test]
fn device_without_pulse_limits_is_warned_of() {
    let mut seed = gate_level_seed();
    let couplers = seed["calibration_config"]["coupler"]
        .as_array_mut()
        .unwrap();
    couplers.truncate(1);
    let mut config = config_of("runner_config.toml", &seed);
    config.pulse_limits = None;

    let findings = check_configs(&config, &hardware_config()).unwrap();

    let warning = "sets no pulse_limits in its runner config, so it refuses pulse-level jobs";
    assert!(findings.iter().any(|finding| !finding.is_error
        && finding.subject == "device"
        && finding.message == warning));
    assert!(findings.iter().all(|finding| !finding.is_error));
}

#[test]
fn device_without_calibration_is_an_error() {
    let mut config = seed_config();
    config.calibration_config = None;

    assert_eq!(
        check_configs(&config, &hardware_config()).unwrap(),
        [Finding {
            is_error: true,
            subject: "device".to_owned(),
            message: "has no calibration, which gate-level jobs compile from".to_owned(),
        }]
    );
}
