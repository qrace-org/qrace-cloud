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

//! The device's runner config, properties and calibration

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use qrace_runner::libs::circuits::defcals::add_pulse_calibration;
use qrace_runner::libs::config;
use qrace_runner::libs::config::device_parameters::{
    ChipConfig, Device, DeviceCalibration, FrameKind, GeneralConfig, PhaseDirection, RunnerConfig,
    SimulatorConfig,
};
use serde_json::{Value, json};

use crate::utils::settings::{fixture, load_toml, save_toml};

/// The runner config of a fixture, with its seed
fn load(settings: &str, seed: &str) -> RunnerConfig {
    RunnerConfig::from_toml(&fixture(settings), &fixture(seed)).unwrap()
}

#[test]
fn online_date_defaults_to_when_the_config_is_made() {
    let before = chrono::Utc::now();

    let config = GeneralConfig::from_value(&json!({
        "name": "loke", "num_qubits": 1, "num_couplers": 0, "num_resonators": 1,
        "dt": 1, "dtm": 1,
    }))
    .unwrap();

    let date = chrono::DateTime::parse_from_rfc3339(&config.online_date).unwrap();
    assert!(date.timestamp() >= before.timestamp());
    assert!(config.online_date.ends_with('Z'));
}

#[test]
fn couplers_of_a_config_take_their_qubits_from_its_coupling_dict() {
    for (settings, seed) in [
        ("runner_config.simq2.toml", "sim_2q.seed.toml"),
        ("runner_config.toml", "dummy_system.seed.toml"),
    ] {
        let config = load(settings, seed);

        let calibration = DeviceCalibration::from_config(&config).unwrap();

        for coupler in calibration.couplers.as_ref().unwrap() {
            let mut roles = [
                coupler.control_qubit.clone().unwrap(),
                coupler.target_qubit.clone().unwrap(),
            ];
            roles.sort();
            let (first, second) =
                &config.device_config.coupling_dict[coupler.short_name.as_ref().unwrap()];
            let mut expected = [first.clone(), second.clone()];
            expected.sort();
            assert_eq!(roles, expected);
        }
        assert!(
            !calibration
                .to_calibration_config()
                .unwrap()
                .coupler
                .is_empty()
        );
    }
}

#[test]
fn a_coupler_missing_from_the_coupling_dict_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let mut seed = load_toml(&fixture("sim_2q.seed.toml"));
    for coupler in seed["calibration_config"]["coupler"]
        .as_array_mut()
        .unwrap()
    {
        let coupler = coupler.as_object_mut().unwrap();
        for field in ["full_name", "control_qubit", "target_qubit"] {
            coupler.remove(field);
        }
        coupler.insert("id".to_owned(), "u0".into());
    }
    let seed_file = folder.path().join("seed.toml");
    save_toml(&seed_file, &seed);
    let mut config =
        RunnerConfig::from_toml(&fixture("runner_config.simq2.toml"), &seed_file).unwrap();
    config.device_config.coupling_dict.clear();

    let error = DeviceCalibration::from_config(&config).unwrap_err();

    assert!(error.to_string().contains("u0"), "{error}");
}

#[test]
fn qubits_out_of_the_order_of_their_numbers_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    let text = std::fs::read_to_string(fixture("runner_config.simq2.toml")).unwrap();
    let swapped = folder.path().join("runner_config.toml");
    std::fs::write(
        &swapped,
        text.replace(
            r#"qubit_ids = [ "q12", "q13" ]"#,
            r#"qubit_ids = [ "q13", "q12" ]"#,
        ),
    )
    .unwrap();

    let error = RunnerConfig::from_toml(&swapped, &fixture("sim_2q.seed.toml")).unwrap_err();

    assert!(
        error
            .to_string()
            .contains("not in the order of their numbers"),
        "{error}"
    );
}

#[test]
fn a_new_simulated_chip_takes_pulses_on_all_its_frames() {
    let folder = tempfile::tempdir().unwrap();
    let share = folder.path().join("share");
    let status = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/pkg/share.sh"))
        .arg(&share)
        .status()
        .unwrap();
    assert!(status.success());

    for (settings, seed, frames) in [
        ("runner_config.simq1.toml", "sim_1q.seed.toml", 2),
        ("runner_config.simq2.toml", "sim_2q.seed.toml", 5),
    ] {
        let examples = share.join("examples");
        let config =
            RunnerConfig::from_toml(&examples.join(settings), &examples.join(seed)).unwrap();

        let calibration = DeviceCalibration::from_config(&config).unwrap();
        let calibration = add_pulse_calibration(calibration, &config, None).unwrap();

        assert_eq!(calibration.frames.unwrap().len(), frames, "{settings}");
        let limits = config.pulse_limits.unwrap();
        for kind in [FrameKind::Drive, FrameKind::Readout, FrameKind::Coupler] {
            assert_eq!(limits.max_amplitude[&kind], 1.0);
        }
    }
}

/// The config of the simulated device of two qubits with the device config's values set
fn get_config_with(
    folder: &Path,
    device_config: &Value,
) -> Result<RunnerConfig, config::ConfigError> {
    let mut settings = load_toml(&fixture("runner_config.simq2.toml"));
    for (key, value) in device_config.as_object().unwrap() {
        settings["device_config"][key] = value.clone();
    }
    let file = folder.join("runner_config.toml");
    save_toml(&file, &settings);
    RunnerConfig::from_toml(&file, &fixture("sim_2q.seed.toml"))
}

#[test]
fn the_deprecated_reverse_phase_qubits_are_ahead_unless_directed() {
    let folder = tempfile::tempdir().unwrap();

    let config = get_config_with(
        folder.path(),
        &json!({
            "reverse_phase_qubits": ["q12", "q13", "q99"],
            "phase_directions": {"q13": "behind"},
        }),
    )
    .unwrap();

    let directions = &config.device_config.phase_directions;
    assert_eq!(directions.len(), 2);
    assert_eq!(directions["q12"], PhaseDirection::Ahead);
    assert_eq!(directions["q13"], PhaseDirection::Behind);
}

#[test]
fn a_phase_direction_of_no_qubit_or_no_direction_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    for (directions, message) in [
        (json!({"q99": "ahead"}), "q99"),
        (json!({"q12": "sideways"}), "ahead"),
    ] {
        let error =
            get_config_with(folder.path(), &json!({"phase_directions": directions})).unwrap_err();

        assert!(error.to_string().contains(message), "{error}");
    }
}

#[test]
fn device_sends_each_config_value_once_under_its_own_name() {
    let config = load("runner_config.simq2.toml", "sim_2q.seed.toml");
    let general = &config.general_config;

    let got = serde_json::to_value(Device::from_config(&config).unwrap()).unwrap();

    let expected = [
        "name",
        "version",
        "number_of_qubits",
        "last_online",
        "is_online",
        "basis_gates",
        "coupling_map",
        "coordinates",
        "is_simulator",
        "coupling_dict",
        "characterized",
        "open_pulse",
        "meas_map",
        "description",
        "number_of_couplers",
        "number_of_resonators",
        "dt",
        "dtm",
        "qubit_ids",
        "meas_lo_freq",
        "qubit_lo_freq",
        "gates",
        "is_active",
        "qubit_ids_coupler_map",
        "pulse_limits",
    ];
    assert_eq!(keys(&got), expected.into_iter().collect());
    assert_eq!(got["number_of_qubits"], general.num_qubits);
    assert_eq!(got["number_of_couplers"], general.num_couplers);
    assert_eq!(got["number_of_resonators"], general.num_resonators);
    assert_eq!(got["is_simulator"], general.simulator);
    assert_eq!(got["last_online"], general.online_date.as_str());
}

/// The table's keys, in order
fn keys(value: &Value) -> BTreeSet<&str> {
    value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn calibration_drops_what_its_seed_holds_beyond_its_fields() {
    let folder = tempfile::tempdir().unwrap();
    let mut seed = load_toml(&fixture("sim_2q.seed.toml"));
    for kind in ["qubit", "readout_resonator", "coupler"] {
        seed["calibration_config"][kind][0]["legacy_note"] = "from an older seed".into();
    }
    let seed_file = folder.path().join("sim_2q.seed.toml");
    save_toml(&seed_file, &seed);
    let config = RunnerConfig::from_toml(&fixture("runner_config.simq2.toml"), &seed_file).unwrap();

    let calibration = DeviceCalibration::from_config(&config).unwrap();

    let got = serde_json::to_value(&calibration).unwrap();
    for (kind, part) in [
        ("qubits", "name"),
        ("resonators", "name"),
        ("couplers", "short_name"),
    ] {
        for item in got[kind].as_array().unwrap() {
            assert!(!keys(item).contains("legacy_note"));
            assert!(keys(item).contains(part));
        }
    }
}

#[test]
fn device_lists_the_gates_gate_level_jobs_compile() {
    for (settings, seed, cz) in [
        ("runner_config.simq1.toml", "sim_1q.seed.toml", None),
        ("runner_config.simq2.toml", "sim_2q.seed.toml", Some("cz")),
    ] {
        let got = Device::from_config(&load(settings, seed)).unwrap();

        let mut expected = vec!["rz", "sx", "x", "rx", "measure", "reset", "delay"];
        expected.extend(cz);
        assert_eq!(got.basis_gates, expected);
    }
}

#[test]
fn only_a_simulated_device_is_a_twin() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = load_toml(&fixture("runner_config.toml"));
    settings["general_config"]["simulator"] = false.into();
    settings["general_config"]["twin_of"] = "loke".into();
    let file = folder.path().join("runner_config.toml");
    save_toml(&file, &settings);

    let error = RunnerConfig::from_toml(&file, &fixture("sim_2q.seed.toml")).unwrap_err();

    assert!(
        error
            .to_string()
            .contains("twin_of is for a simulated device")
    );
}

#[test]
fn a_simulator_section_takes_a_chip() {
    let config = load("runner_config.simq2.toml", "dummy_system.seed.toml");

    let chip = config.simulator.unwrap().chip;
    let mut qubits: Vec<&String> = chip.qubits.keys().collect();
    qubits.sort();
    assert_eq!(qubits, ["q12", "q13"]);
    let couplings = &chip.couplers["q12_q13"].couplings;
    assert_eq!(couplings.len(), 2);
    assert_eq!((couplings["q12"], couplings["q13"]), (0.1e9, 0.1e9));
}

#[test]
fn a_simulated_chip_takes_a_noise_seed() {
    let config = load("runner_config.simq1.toml", "dummy_system.seed.toml");

    assert_eq!(config.simulator.unwrap().chip.noise_seed, Some(1));
}

/// The test chip, of q12 and q13 and their coupler, as `model_dump` gives it
fn chip() -> Value {
    let settings = load_toml(&fixture("runner_config.simq2.toml"));
    let chip = ChipConfig::from_value(&settings["simulator"]["chip"]).unwrap();
    serde_json::to_value(chip).unwrap()
}

#[test]
fn a_simulator_section_refuses_a_seed_of_its_own() {
    let error = SimulatorConfig::from_value(&json!({"chip": chip(), "seed": 1})).unwrap_err();

    assert!(
        error.to_string().contains("its chip's noise_seed"),
        "{error}"
    );
}

#[test]
fn an_impossible_chip_is_refused() {
    let cases = [
        (
            json!({"qubits": {"q12": {"t2": 2e-4}}}),
            "longer than twice t1",
        ),
        (
            json!({"resonators": {"q13": null}}),
            "qubits ['q13'] have no resonator",
        ),
        (
            json!({"couplers": {"q12_q13": {"couplings": {"q13": null}}}}),
            "two qubits",
        ),
        (
            json!({"couplers": {"q12_q13": {"couplings": {"q13": null, "q14": 1e8}}}}),
            "not named for the qubits it couples",
        ),
        (
            json!({"couplers": {"q12_q15": {
                "max_frequency": 7e9, "anharmonicity": -1e8, "flux_per_amplitude": 0.1,
                "couplings": {"q12": 1e8, "q15": 1e8},
            }}}),
            "couples qubits ['q15'] the chip lacks",
        ),
        (
            json!({"resonators": {"q12": {"amplitude": 0.5}}}),
            "a resonator takes no amplitude or phase",
        ),
    ];
    for (change, message) in cases {
        // a null stands for the Python test's None, which removes its key
        let merged = merge(&chip(), &change);

        let error = ChipConfig::from_value(&merged).unwrap_err();

        assert!(error.to_string().contains(message), "{error}");
    }
}

/// The base with the change's values over its own, a null removing a key
fn merge(base: &Value, change: &Value) -> Value {
    let mut merged = base.clone();
    for (key, value) in change.as_object().unwrap() {
        let table = merged.as_object_mut().unwrap();
        if value.is_null() {
            table.remove(key);
        } else if value.is_object() && table.get(key).is_some_and(Value::is_object) {
            let inner = merge(&table[key], value);
            table.insert(key.clone(), inner);
        } else {
            table.insert(key.clone(), value.clone());
        }
    }
    merged
}

#[test]
fn the_qutip_simulators_readout_points_are_refused() {
    let error = SimulatorConfig::from_value(&json!({
        "readout_iq": {"q12": [[1, 0], [-1, 0]]}, "readout_noise": 0.1,
    }))
    .unwrap_err();

    assert!(
        error.to_string().contains("takes a chip, its readout_iq"),
        "{error}"
    );
}

/// The test device's runner config with the TOML added to it
fn load_with(added: &str) -> Result<RunnerConfig, config::ConfigError> {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("runner_config.toml");
    let config = std::fs::read_to_string(fixture("runner_config.toml")).unwrap();
    std::fs::write(&file, format!("{config}\n{added}")).unwrap();
    RunnerConfig::from_toml(&file, &fixture("dummy_system.seed.toml"))
}

#[test]
fn recipes_are_read_by_name() {
    let config = load_with(
        "[recalibration.recipes.readout_hourly]\nlabel = \"Readout, hourly\"\n\
         nodes = [\"resonator_spectroscopy\", \"ro_amplitude_two_state_optimization\"]\n\
         trigger = \"scheduled\"\ninterval = 3600\n\
         [recalibration.recipes.benchmark_only]\nlabel = \"Benchmarking\"\n\
         nodes = [\"randomized_benchmarking\"]\ntrigger = \"manual\"\n",
    )
    .unwrap();

    let names: Vec<&str> = config.recipes.keys().map(String::as_str).collect();
    assert_eq!(names, ["benchmark_only", "readout_hourly"]);
    let hourly = &config.recipes["readout_hourly"];
    assert_eq!(hourly.label, "Readout, hourly");
    assert_eq!(hourly.nodes[1], "ro_amplitude_two_state_optimization");
    assert_eq!(
        (hourly.trigger(), hourly.interval),
        ("scheduled", Some(3600))
    );
    let manual = &config.recipes["benchmark_only"];
    assert_eq!((manual.trigger(), manual.interval), ("manual", None));
}

#[test]
fn a_config_without_the_section_has_no_recipes() {
    assert!(load_with("").unwrap().recipes.is_empty());
}

#[test]
fn a_wrong_recipe_is_refused_naming_it_and_the_field() {
    let cases = [
        // (the recipe's name, its fields, the field that is wrong)
        (
            "Bad-Name",
            "label='x'\nnodes=['t1']\ntrigger='manual'",
            "name",
        ),
        ("a", "nodes=['t1']\ntrigger='manual'", "label"),
        ("a", "label=''\nnodes=['t1']\ntrigger='manual'", "label"),
        ("a", "label='x'\ntrigger='manual'", "nodes"),
        ("a", "label='x'\nnodes=[]\ntrigger='manual'", "nodes"),
        (
            "a",
            "label='x'\nnodes=['t1','t1']\ntrigger='manual'",
            "nodes",
        ),
        ("a", "label='x'\nnodes=[1]\ntrigger='manual'", "nodes.0"),
        ("a", "label='x'\nnodes=['t1']", "trigger"),
        ("a", "label='x'\nnodes=['t1']\ntrigger='daily'", "trigger"),
        (
            "a",
            "label='x'\nnodes=['t1']\ntrigger='scheduled'",
            "interval",
        ),
        (
            "a",
            "label='x'\nnodes=['t1']\ntrigger='scheduled'\ninterval=0",
            "interval",
        ),
        (
            "a",
            "label='x'\nnodes=['t1']\ntrigger='scheduled'\ninterval=1.5",
            "interval",
        ),
        (
            "a",
            "label='x'\nnodes=['t1']\ntrigger='manual'\ninterval=5",
            "interval",
        ),
        (
            "a",
            "label='x'\nnodes=['t1']\ntrigger='manual'\ncron='x'",
            "cron",
        ),
    ];

    for (name, fields, wrong) in cases {
        let error = load_with(&format!("[recalibration.recipes.{name}]\n{fields}\n"))
            .expect_err(fields)
            .to_string();

        let place = format!("\nrecalibration.recipes.{name}.{wrong}\n");
        assert!(error.contains(&place), "{fields}: {error}");
    }
}

#[test]
fn an_unknown_key_of_the_recalibration_section_is_refused() {
    let error = load_with("[recalibration]\nrecipe = 1\n").unwrap_err();

    assert!(
        error.to_string().contains("recalibration.recipe"),
        "{error}"
    );
}
