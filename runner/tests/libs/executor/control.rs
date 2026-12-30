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

//! The executor on the twin, the parts that run or wire the chip. Its parts that compile alone
//! are libs::circuits's

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::time::Duration;

use num_complex::Complex64;
use qrace_control::spirack::{ModuleType, SpiRack};
use qrace_runner::libs::config;
use qrace_runner::libs::config::Calibrator;
use qrace_runner::libs::config::device_parameters::SimulatorConfig;
use qrace_runner::libs::config::hardware::load_hardware_config;
use qrace_runner::libs::executor::QraceControlExecutor;
use qrace_runner::libs::executor::twin::{get_biases, get_chip, get_wiring};
use qrace_runner::libs::results::{Acquisitions, NativeConfig};
use serde_json::json;

use crate::utils::executor::{
    BELL_STATE, SHOTS, check_shares, chip_executor, chip_options, fixture, load_toml,
    on_large_stack, run, run_as, save_toml,
};

#[test]
fn the_chip_ends_in_the_states_the_circuit_says() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let executor = chip_executor(folder.path());

        for (body, expected) in [
            ("", &[("00", 1.0)][..]),
            ("x $0;", &[("10", 1.0)]),
            ("x $1;", &[("01", 1.0)]),
            ("h $0;\nz $0;\nh $0;\nx $1;", &[("11", 1.0)]),
            (BELL_STATE, &[("00", 0.5), ("11", 0.5)]),
        ] {
            check_shares(&executor, body, expected, 0.1);
        }
    });
}

#[test]
fn a_set_phase_sets_the_frame_to_it_as_openpulse_says() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let executor = chip_executor(folder.path());

        // a set_phase sets the frame's phase, undoing the rz and the CZ's phase
        // correction; the seed's CZ leaves some 10% of shots in 11 on either twin
        for (body, expected, tolerance) in [
            (
                "sx $0;\nrz(pi) $0;\ncal { set_phase(q12_drive, 0); }\nsx $0;",
                &[("10", 1.0)],
                0.15,
            ),
            (
                "sx $0;\ncal { set_phase(q12_drive, pi); }\nsx $0;",
                &[("00", 1.0)],
                0.15,
            ),
            (
                "x $1;\nh $0;\ncz $0, $1;\ncal { set_phase(q12_drive, 0); }\nh $0;",
                &[("01", 1.0)],
                0.2,
            ),
        ] {
            check_shares(&executor, body, expected, tolerance);
        }
    });
}

#[test]
fn the_acquisitions_are_one_per_channel() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let executor = chip_executor(folder.path());
        let body = "x $0;\nc[0] = measure $0;\nc[1] = measure $1;";
        for (meas_return, count) in [("single", 200), ("avg", 1)] {
            let (duration, dataset) = run(&executor, body, 2, meas_return, 200).unwrap();

            assert_eq!(dataset.keys().copied().collect::<Vec<_>>(), [0, 1]);
            assert_eq!(dataset[&0].get_values().len(), count);
            // each shot lasts the shot of its program, about the half millisecond it
            // idles
            assert!((duration - 200.0 * 503e-6).abs() <= 0.01 * 200.0 * 503e-6);
        }
    });
}

/// The IQ point that a trace integrates to
fn integrate(acquisitions: &Acquisitions) -> Complex64 {
    let Acquisitions::Trace {
        values,
        frequency,
        start,
    } = acquisitions
    else {
        panic!("{acquisitions:?} is no trace");
    };
    let mut sum = Complex64::default();
    for (sample, value) in values.iter().enumerate() {
        let time = start + sample as f64 * 1e-9;
        sum += value * Complex64::from_polar(1.0, -2.0 * PI * frequency * time);
    }
    sum / values.len() as f64
}

#[test]
fn a_trace_integrates_to_the_iq_point_of_its_measurement() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let executor = chip_executor(folder.path());
        // q12 is measured twice, and q13 on the same feedline meanwhile
        let measure = "c[0] = measure $0;\nc[1] = measure $1;\nc[2] = measure $0;";
        let raw = NativeConfig::from_measurement_settings(0, "avg", SHOTS).unwrap();

        for gates in ["", "x $0;\nx $1;\n"] {
            let body = format!("{gates}{measure}");
            let (points_duration, points) = run(&executor, &body, 3, "avg", SHOTS).unwrap();
            let (traces_duration, traces) = run_as(&executor, &body, 3, &raw).unwrap();

            assert_eq!(traces.len(), 3);
            assert!((traces_duration - 3.0 * points_duration).abs() < 1e-9);
            for (channel, trace) in &traces {
                let point = points[channel].get_values()[0];
                let integrated = integrate(trace);
                assert!(
                    (integrated - point).norm() <= 0.05 * point.norm(),
                    "channel {channel} of {gates:?}: {integrated} is not {point}"
                );
            }
        }
    });
}

/// The simulated chip of the two qubit fixtures
fn chip_config() -> config::device_parameters::ChipConfig {
    let folder = tempfile::tempdir().unwrap();
    let seed_file = fixture("sim_2q.seed.toml");
    let options = chip_options(folder.path(), &seed_file, None, Calibrator::None);
    options.runner_config.simulator.expect("a simulator").chip
}

#[test]
fn the_twin_is_wired_as_the_hardware_config_connects_the_cluster() {
    let hardware = load_hardware_config(&fixture("dummy-hardware-config.json")).unwrap();

    let wiring = get_wiring(&chip_config(), &hardware, "clusterA", &BTreeMap::new()).unwrap();
    let wiring = serde_json::to_value(wiring).unwrap();

    let port = |slot: u32, index: u32| json!({"component": "clusterA", "slot": slot, "index": index, "gain": 0.0});
    assert_eq!(
        wiring["drives"],
        json!({"q12": port(7, 0), "q13": port(8, 0)})
    );
    assert_eq!(
        wiring["fluxes"],
        json!({"q12_q13": {"port": port(11, 1), "mixer_frequency": 4.4e9}})
    );
    let feedlines = wiring["feedlines"].as_array().unwrap();
    assert_eq!(feedlines.len(), 1);
    assert_eq!(feedlines[0]["transmons"], json!(["q12", "q13"]));
    assert_eq!(feedlines[0]["source"], port(17, 0));
    assert_eq!(feedlines[0]["sink"], port(17, 0));
}

#[test]
fn the_twins_chip_is_the_runner_configs_with_its_flux_rounding() {
    let mut chip_config = chip_config();
    let hardware = load_hardware_config(&fixture("dummy-hardware-config.json")).unwrap();

    let chip = get_chip(&chip_config, &hardware).unwrap();

    assert_eq!(chip.transmons.len(), chip_config.qubits.len());
    assert!(
        chip.transmons
            .keys()
            .all(|name| chip_config.qubits.contains_key(name))
    );
    assert_eq!(chip_config.flux_phase_bins, 64);
    assert_eq!(chip.flux_phase_bins, Some(64));
    for (name, coupler) in &chip.couplers {
        let per_amplitude = chip_config.couplers[name].flux_per_amplitude;
        assert_eq!(coupler.flux_per_amplitude, 2.0 * per_amplitude);
    }
    chip_config.flux_phase_bins = 0;
    assert_eq!(
        get_chip(&chip_config, &hardware).unwrap().flux_phase_bins,
        None
    );

    let settings = load_toml(&fixture("runner_config.simq2.toml"));
    let mut simulator = settings["simulator"].clone();
    simulator["chip"]["flux_phase_bins"] = json!(2);
    let error = SimulatorConfig::from_value(&simulator).unwrap_err();
    assert!(error.to_string().contains("flux_phase_bins"), "{error}");
}

#[test]
fn the_twin_biases_each_coupler_on_its_dac_of_the_spi_config() {
    let config = |name: &str| {
        toml::from_str(&format!(
            "[q12_q13]\nspi_module_number = 1\ndac_name = \"{name}\""
        ))
        .unwrap()
    };

    let biases = get_biases(&config("dac2"), "spi_rack").unwrap();

    let bias = &biases["q12_q13"];
    assert_eq!(
        (bias.component.as_str(), bias.module, bias.dac),
        ("spi_rack", 1, 2)
    );
    let error = get_biases(&config("dac4"), "spi").unwrap_err();
    assert_eq!(
        error.to_string(),
        "q12_q13's dac_name dac4 is not dac0 to dac3"
    );
}

/// The twin's rack starts at 0 A, where a real one keeps the currents of the
/// recalibration before; q12_q13 is on module 1, DAC 1, of the SPI config
#[test]
fn the_twins_couplers_start_at_their_calibrated_parking_currents() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let mut seed = load_toml(&fixture("sim_2q.seed.toml"));
        seed["calibration_config"]["coupler"][0]["cz_pulse_dc_bias"] = json!(-2e-4);
        let seed_file = folder.path().join("seed.toml");
        save_toml(&seed_file, &seed);
        let executor = QraceControlExecutor::new(chip_options(
            folder.path(),
            &seed_file,
            None,
            Calibrator::None,
        ))
        .unwrap();

        let address = executor.spi_port().expect("a rack");
        let mut rack = SpiRack::connect(address, Duration::from_secs(1)).unwrap();
        rack.add_spi_module(1, ModuleType::S4g).unwrap();
        let current = rack.get_current(1, 1).unwrap();

        assert!((current - -2e-4).abs() <= 1e-6, "{current}");
    });
}
