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

//! qrace-tuner's device state as the device's calibration; its recalibration on the twin is
//! qrace-backend-executor's to test

#[path = "../../circuits/tests/common/mod.rs"]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use common::{env, fixture, gate_level_config};
use qrace_backend_calibrator::{
    CalibrationFiles, CalibratorError, QraceTunerCalibrator, check_recipes, get_calibration,
    qrace_tuner::{DeviceState, Format},
    to_compact_json,
};
use qrace_backend_config::Calibrator;
use qrace_backend_config::device_parameters::{BackendConfig, Recipe, Scalar};
use serde_json::json;

/// The tuner's device state of the JSON
fn state(document: &serde_json::Value) -> DeviceState {
    DeviceState::parse(&document.to_string(), Format::Json).unwrap()
}

/// Whether the two are within a millionth of each other
fn close(first: f64, second: f64) -> bool {
    (first - second).abs() <= 1e-6 * second.abs()
}

#[test]
fn a_missing_config_of_qrace_tuner_is_named() {
    let folder = tempfile::tempdir().unwrap();
    let files = CalibrationFiles {
        seed_file: folder.path().join("seed.toml"),
        device_config: folder.path().join("device_config.toml"),
        spi_config: folder.path().join("spi_config.toml"),
        node_config: fixture("chip_node_config.toml"),
    };

    let error = QraceTunerCalibrator::new(files).unwrap_err();

    assert!(matches!(error, CalibratorError::MissingConfig(_)));
    assert!(error.to_string().starts_with("qrace-tuner's config "));
}

#[test]
fn the_configs_give_the_couplers_roles_and_the_results_file() {
    let folder = tempfile::tempdir().unwrap();
    let calibrator = QraceTunerCalibrator::new(CalibrationFiles {
        seed_file: folder.path().join("sim_2q.rough.seed.toml"),
        device_config: fixture("chip_calib_device_config.toml"),
        spi_config: env::fixture("dummy_spi_config.calib.toml"),
        node_config: fixture("chip_node_config.toml"),
    })
    .unwrap();

    assert_eq!(
        calibrator.results_file(),
        folder.path().join("sim_2q.rough.seed.qrace-tuner.json")
    );
    for (name, (control, target)) in calibrator.coupler_roles() {
        assert!(name.contains(&control) && name.contains(&target), "{name}");
    }
}

#[test]
fn the_tuners_state_is_the_devices_calibration() {
    let state = state(&json!({
        "transmons": {
            "q12": {
                "clock_freqs": {"f01": 4.5116e9},
                "rxy": {"amp180": 0.1, "duration": 2.8e-8, "motzoi": -0.1},
                "extended_clock_freqs": {"readout_2state_opt": 7.2601e9},
                "measure": {"acq_delay": 2.2e-7, "pulse_duration": 2.5e-6},
                "measure_2state_opt": {"pulse_amp": 0.05},
                "lda_coef_0": 1.0,
                "lda_coef_1": 2.0,
                "lda_intercept": 3.0,
            }
        },
        "couplers": {
            "q12_q13": {
                "cz_mixer_frequency": 5e9,
                "cz_pulse_frequency": 489.6e6,
                "cz_pulse_amplitude": 0.4,
                "cz_pulse_duration": 3e-7,
                "parking_current": 1e-5,
                "cz_dynamic_control": 90.0,
                "cz_dynamic_target": -45.0,
            }
        },
        "cs": {},
    }));
    let roles = BTreeMap::from([("q12_q13".to_owned(), ("q13".to_owned(), "q12".to_owned()))]);

    let calibration = get_calibration(&state, &gate_level_config(), &roles, None).unwrap();

    let [qubit] = &calibration.qubits[..] else {
        panic!("one qubit: {:?}", calibration.qubits)
    };
    assert_eq!(qubit.frequency.as_ref().unwrap().value, 4.5116e9);
    assert_eq!(qubit.pi_pulse_amplitude.as_ref().unwrap().value, 0.1);
    assert!(close(
        qubit.pulse_sigma.as_ref().unwrap().value,
        2.8e-8 / 8.0
    ));
    let resonators = calibration.resonators.as_ref().unwrap();
    assert_eq!(resonators.len(), 1);
    assert_eq!(resonators[0].frequency.as_ref().unwrap().value, 7.2601e9);
    assert_eq!(resonators[0].pulse_amplitude.as_ref().unwrap().value, 0.05);
    assert_eq!(
        calibration.discriminators.as_ref().unwrap()["lda"]["q12"],
        json!({"coef_0": 1.0, "coef_1": 2.0, "intercept": 3.0})
    );
    let [coupler, kept] = &calibration.couplers.as_ref().unwrap()[..] else {
        panic!("two couplers: {:?}", calibration.couplers)
    };
    assert_eq!(coupler.full_name.as_deref(), Some("q12_q13"));
    assert_eq!(kept.full_name.as_deref(), Some("q12_q14"));
    assert_eq!(coupler.control_qubit.as_deref(), Some("q13"));
    assert_eq!(coupler.target_qubit.as_deref(), Some("q12"));
    // the CZ's clock, below the mixer, as tergite-tuner's
    assert!(close(
        coupler.frequency.as_ref().unwrap().value,
        5e9 - 489.6e6
    ));
    assert_eq!(coupler.cz_pulse_dc_bias.as_ref().unwrap().value, 1e-5);
    let phase = |value: &Scalar| match value {
        Scalar::Float(number) => *number,
        other => panic!("not a float: {other:?}"),
    };
    assert!(close(
        phase(&coupler.control_rz_lambda.as_ref().unwrap().value),
        PI / 2.0
    ));
    assert!(close(
        phase(&coupler.target_rz_lambda.as_ref().unwrap().value),
        -PI / 4.0
    ));
}

#[test]
fn a_coupler_the_tuner_did_not_calibrate_keeps_its_calibration() {
    let config = gate_level_config();
    let state = state(&json!({
        "transmons": {},
        "couplers": {"q12_q13": {"cz_pulse_amplitude": 0.9}},
    }));

    let calibration =
        get_calibration(&state, &config, &BTreeMap::new(), Some(&BTreeSet::new())).unwrap();

    let coupler = &calibration.couplers.as_ref().unwrap()[0];
    let seeds = &config.calibration_config.as_ref().unwrap().coupler[0];
    assert_eq!(coupler.full_name.as_deref(), Some("q12_q13"));
    let amplitude = coupler.cz_pulse_amplitude.as_ref().unwrap().value;
    assert_eq!(
        serde_json::to_value(&seeds["cz_pulse_amplitude"]).unwrap(),
        json!(amplitude)
    );
    assert_ne!(amplitude, 0.9);
}

#[test]
fn a_qubit_whose_states_were_not_told_apart_is_refused() {
    let state = state(&json!({"transmons": {"q12": {"lda_coef_0": 1.0}}}));

    let error = get_calibration(&state, &gate_level_config(), &BTreeMap::new(), None).unwrap_err();

    let message = error.to_string();
    assert!(
        message.contains("the states of q12 were not told apart"),
        "{message}"
    );
}

#[test]
fn the_state_is_written_compact_with_its_keys_sorted() {
    let state = state(&json!({
        "transmons": {"q12": {"b": {"d": 1, "c": 2.5}, "a": 1e-5}},
        "couplers": {},
        "cs": {"q12": {"rabi_oscillations": "calibrated"}},
    }));

    assert_eq!(
        to_compact_json(&state).unwrap(),
        concat!(
            r#"{"transmons":{"q12":{"a":0.00001,"b":{"c":2.5,"d":1}}},"couplers":{},"#,
            r#""cs":{"q12":{"rabi_oscillations":"calibrated"}}}"#
        )
    );
}

/// The test device's config with one recipe of the nodes
fn config_with_recipe(nodes: &[&str]) -> BackendConfig {
    let mut config = gate_level_config();
    let recipe = Recipe {
        label: "A recipe".to_owned(),
        nodes: nodes.iter().map(|node| (*node).to_owned()).collect(),
        interval: None,
    };
    config.recipes.insert("mine".to_owned(), recipe);
    config
}

#[test]
fn a_recipe_of_the_tuners_nodes_is_accepted() {
    let config = config_with_recipe(&["t1", "cz_rb", "randomized_benchmarking"]);

    check_recipes(&config, Calibrator::QraceTuner).unwrap();
}

#[test]
fn a_recipe_of_an_unknown_node_is_refused() {
    let config = config_with_recipe(&["t1", "t3"]);

    let error = check_recipes(&config, Calibrator::QraceTuner).unwrap_err();

    let message = error.to_string();
    assert!(
        message.contains("recalibration.recipes.mine.nodes.1"),
        "{message}"
    );
    assert!(message.contains("'t3' is not a node"), "{message}");
}

#[test]
fn any_recipe_is_refused_without_a_calibrator() {
    let config = config_with_recipe(&["t1"]);

    let error = check_recipes(&config, Calibrator::None).unwrap_err();

    assert!(
        error.to_string().contains("recalibration.recipes.mine\n"),
        "{error}"
    );
    check_recipes(&gate_level_config(), Calibrator::None).unwrap();
}
