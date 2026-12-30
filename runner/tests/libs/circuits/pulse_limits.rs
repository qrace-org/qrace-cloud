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

//! The limits a device's pulse-level jobs are kept to

use indexmap::IndexMap;
use qrace_runner::libs::circuits::{
    CircuitError, CircuitJobParams, PulseUse, QasmCircuit, UploadError, check_pulse_limits,
    check_upload, get_calibrated_frame_frequencies, read_circuit,
};
use qrace_runner::libs::config::device_parameters::{FrameKind, PulseLimits, RunnerConfig};
use serde_json::json;

use crate::utils::circuits::{config_of, fixture, get_qasm, load_toml};

const FREQUENCIES: [(&str, f64); 3] = [
    ("q12_drive", 5.0e9),
    ("q12_readout", 7.0e9),
    ("q12_q13_coupler", 4.0e9),
];

/// Pulse limits that the tests' blocks are within or beyond
fn limits() -> PulseLimits {
    let by_kind = |drive: f64, readout: f64| {
        IndexMap::from([(FrameKind::Drive, drive), (FrameKind::Readout, readout)])
    };
    PulseLimits {
        max_amplitude: by_kind(0.5, 0.4),
        max_frequency_offset: 10e6,
        max_energy_per_shot: by_kind(1e-8, 1e-7),
        max_energy_per_job: by_kind(1e-6, 1e-5),
        max_pulse_duration: 2e-6,
        max_samples_per_waveform: 1000,
        max_capture_duration: 1e-6,
    }
}

/// The calibrated frequency of each frame
fn frequencies() -> IndexMap<String, f64> {
    FREQUENCIES
        .iter()
        .map(|(frame, frequency)| ((*frame).to_owned(), *frequency))
        .collect()
}

/// The test runner config, its frames of q12 and its coupler to q13 calibrated at the test
/// frequencies
fn config() -> RunnerConfig {
    let mut seed = load_toml(&fixture("dummy_system.seed.toml"));
    let calibration = &mut seed["calibration_config"];
    // q12 is the first qubit, and its coupler to q13 the first coupler
    calibration["qubit"][0]["frequency"] = json!(FREQUENCIES[0].1);
    calibration["readout_resonator"][0]["frequency"] = json!(FREQUENCIES[1].1);
    calibration["coupler"][0]["frequency"] = json!(FREQUENCIES[2].1);
    config_of("runner_config.toml", &seed)
}

/// Checks the circuits against the test limits
fn check(circuits: &[Option<PulseUse>], shots: u64) -> Result<(), String> {
    check_pulse_limits(
        circuits.iter().map(|pulses| (pulses.as_ref(), shots)),
        Some(&limits()),
        &frequencies(),
    )
    .map_err(|error| error.to_string())
}

/// Reads the pulses of the statements, after a defcalgrammar of openpulse, with one bit, on a
/// device whose frames are calibrated as the test frequencies say
fn get_pulses(statements: &str) -> Option<PulseUse> {
    let qasm = get_qasm(&format!("defcalgrammar \"openpulse\";\n{statements}"), 1);
    let circuit = QasmCircuit::new("test", qasm, Some(1));
    read_circuit(&circuit, &config()).unwrap().pulses
}

/// A gate-level job runs on a device whatever its limits, even none
#[test]
fn a_job_without_pulses_is_not_checked() {
    let circuit = get_pulses("x $0;\nc[0] = measure $0;");

    assert_eq!(circuit, None);
    check_pulse_limits([(circuit.as_ref(), 10)], None, &IndexMap::new()).unwrap();
}

#[test]
fn pulses_within_the_limits_pass() {
    let circuit = get_pulses(
        "cal {\n    play(q12_drive, gaussian(0.4, 40ns, 10ns));\n    \
         shift_frequency(q12_drive, -5e6);\n    play(q12_readout, constant(0.3, 500ns));\n    \
         c[0] = capture_v1(q12_readout, 400ns);\n}",
    );

    check(&[circuit], 10).unwrap();
}

#[test]
fn pulses_beyond_a_limit_are_refused() {
    let cases = [
        (
            "play(q12_drive, constant(0.6, 4dt));",
            "the amplitude of a waveform on q12_drive, 0.6, is beyond the device's limit of 0.5",
        ),
        (
            "play(q12_q13_coupler, constant(0.1, 4dt));",
            "coupler frames may not be played on this device",
        ),
        (
            "set_frequency(q12_drive, 5.02e9);",
            "moving q12_drive from its calibrated frequency, 20 MHz, is beyond the device's \
             limit of 10 MHz",
        ),
        (
            "shift_frequency(q12_drive, 6e6);\nshift_frequency(q12_drive, 6e6);",
            "moving q12_drive from its calibrated frequency, 12 MHz, is beyond",
        ),
        (
            "play(q12_drive, constant(0.1, 1100dt));",
            "the samples of a waveform on q12_drive, 1100, is beyond the device's limit of \
             1000",
        ),
        (
            "c[0] = capture_v1(q12_readout, 1.5us);",
            "a capture on q12_readout, 1.5 us, is beyond the device's limit of 1 us",
        ),
        (
            "play(q12_readout, constant(0.4, 800ns));\n\
             play(q12_readout, constant(0.4, 800ns));",
            "the energy on q12_readout in a shot, 2.56e-07, is beyond the device's limit of \
             1e-07",
        ),
        (
            "delay[3us] q12_drive;",
            "the pulse-level blocks of a shot, 3 us, is beyond the device's limit of 2 us",
        ),
        (
            "play(q14_drive, constant(0.1, 4dt));",
            "frame q14_drive is not one of the device's",
        ),
    ];
    for (pulses, message) in cases {
        let circuit = get_pulses(&format!("cal {{\n{pulses}\n}}"));

        let error = check(&[circuit], 10).expect_err(pulses);

        assert!(error.contains(message), "{pulses}: {error}");
    }
}

/// A drive of 0.3 for 100 ns is 9e-9 a shot, within the limit of a shot, but its 60 shots in
/// each of two circuits are beyond the job's
#[test]
fn the_energy_over_a_job_counts_each_shot_of_each_circuit() {
    let circuit = get_pulses("cal { play(q12_drive, constant(0.3, 100ns)); }");

    let error = check(&[circuit.clone(), circuit], 60).unwrap_err();

    assert_eq!(
        error,
        "the energy on q12_drive over the job, 1.08e-06, is beyond the device's limit of 1e-06"
    );
}

/// A drive of 0.5 for 100 ns is 5e-4 over the job, within its limit of 1e-3
#[test]
fn a_job_of_traces_plays_a_circuit_once_for_each_measurement() {
    let statements = "cal { play(q12_drive, constant(0.5, 100ns)); }\n\
                      c[0] = measure $0;\nc[0] = measure $0;\nc[0] = measure $0;";
    let qasm = get_qasm(&format!("defcalgrammar \"openpulse\";\n{statements}"), 1);
    let mut params = CircuitJobParams {
        circuits: vec![QasmCircuit::new("test", qasm, Some(1))],
        shots: 20_000,
        meas_level: 1,
        meas_return: "avg".to_owned(),
    };
    check_upload(&config(), &params, true).unwrap();

    params.meas_level = 0;
    let error = check_upload(&config(), &params, true).unwrap_err();

    assert!(matches!(error, UploadError::BeyondLimit(_)), "{error:?}");
}

#[test]
fn a_job_records_no_more_traces_than_it_may() {
    let params = |count: usize| CircuitJobParams {
        circuits: vec![QasmCircuit::new(
            "test",
            get_qasm(&"c[0] = measure $0;\n".repeat(count), 1),
            Some(1),
        )],
        shots: 1,
        meas_level: 0,
        meas_return: "avg".to_owned(),
    };

    check_upload(&config(), &params(256), false).unwrap();
    let error = check_upload(&config(), &params(257), false).unwrap_err();

    assert_eq!(
        error.to_string(),
        "a job of meas_level 0 measures at most 256 times a shot, not 257"
    );
}

#[test]
fn a_device_without_limits_takes_no_pulse_level_jobs() {
    let circuit = get_pulses("cal { play(q12_drive, constant(0.1, 4dt)); }");

    let error = check_pulse_limits([(circuit.as_ref(), 1)], None, &frequencies()).unwrap_err();

    let CircuitError::Unsupported(refusal) = error else {
        panic!("{error}");
    };
    assert_eq!(
        refusal.message,
        "the device takes no pulse-level jobs: its operators have set no pulse limits"
    );
}

/// The runner config of the fixtures, with its seed calibration
fn seeded_config() -> RunnerConfig {
    RunnerConfig::from_toml(
        &fixture("runner_config.toml"),
        &fixture("dummy_system.seed.toml"),
    )
    .unwrap()
}

#[test]
fn the_calibrated_frequencies_are_named_after_the_frames() {
    let got = get_calibrated_frame_frequencies(&seeded_config()).unwrap();

    for frame in ["q12_drive", "q12_readout", "q13_drive", "q12_q13_coupler"] {
        assert!(got.contains_key(frame), "{frame}");
    }
    let seed = load_toml(&fixture("dummy_system.seed.toml"));
    let qubit = seed["calibration_config"]["qubit"]
        .as_array()
        .unwrap()
        .iter()
        .find(|qubit| qubit["id"] == "q12")
        .unwrap();
    assert_eq!(Some(got["q12_drive"]), qubit["frequency"].as_f64());
}

#[test]
fn a_device_without_a_calibration_has_no_calibrated_frequencies() {
    let mut config = seeded_config();
    config.calibration_config = None;

    assert!(
        get_calibrated_frame_frequencies(&config)
            .unwrap()
            .is_empty()
    );
}
