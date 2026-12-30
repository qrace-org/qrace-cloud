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

//! What the tests of the device share: the fixtures, the gate-level seed and the circuits they
//! write

#![allow(dead_code)]

#[path = "../../../config/tests/common/mod.rs"]
pub mod env;

use std::sync::Arc;

use qrace_backend_circuits::{Compiler, QasmCircuit, ReadCircuit, read_circuit};
use qrace_backend_config::device_parameters::BackendConfig;
use qrace_backend_config::hardware::load_hardware_config;
use serde_json::{Value, json};

pub use env::{fixture, load_toml, save_toml};

/// An OpenQASM 3 program of the body, as qiskit 2's qasm3.dumps writes one
pub fn get_qasm(body: &str, num_clbits: u64) -> String {
    let clbits = if num_clbits > 0 {
        format!("bit[{num_clbits}] c;\n")
    } else {
        String::new()
    };
    format!("OPENQASM 3.0;\ninclude \"stdgates.inc\";\n{clbits}{body}\n")
}

/// A circuit of the body, its classical bits as many as given
pub fn circuit(name: &str, body: &str, num_clbits: u64) -> QasmCircuit {
    QasmCircuit::new(name, get_qasm(body, num_clbits), Some(num_clbits))
}

/// Reads a circuit named test of the statements
pub fn read(
    config: &BackendConfig,
    statements: &str,
    num_clbits: u64,
) -> Result<ReadCircuit, String> {
    let qasm = get_qasm(statements, num_clbits);
    let circuit = QasmCircuit::new("test", qasm, (num_clbits > 0).then_some(num_clbits));
    read_circuit(&circuit, config).map_err(|error| error.to_string())
}

/// The test seed, its qubits' frequencies reachable on the dummy clusters and its first
/// coupler, of q12 and q13, calibrated
pub fn gate_level_seed() -> Value {
    let mut seed = load_toml(&fixture("dummy_system.seed.toml"));
    let calibration = &mut seed["calibration_config"];
    for (section, frequencies) in [
        ("qubit", [("q13", 5.2e9), ("q14", 4.7e9)]),
        ("readout_resonator", [("q13", 7.2e9), ("q14", 7.1e9)]),
    ] {
        for entry in calibration[section].as_array_mut().expect("a list") {
            if let Some((_, frequency)) = frequencies.iter().find(|(id, _)| entry["id"] == *id) {
                entry["frequency"] = json!(frequency);
            }
        }
    }
    let coupler = &mut calibration["coupler"][0];
    for (key, value) in [
        ("frequency", 4.0e9),
        ("cz_pulse_amplitude", 0.1),
        ("cz_pulse_duration_before", 8e-9),
        ("cz_pulse_duration_rise", 24e-9),
        ("cz_pulse_duration_constant", 200e-9),
    ] {
        coupler[key] = json!(value);
    }
    seed
}

/// The backend config of the fixtures' TOML file, with the seed
pub fn config_of(backend: &str, seed: &Value) -> BackendConfig {
    let folder = tempfile::tempdir().expect("a folder");
    let seed_file = folder.path().join("seed.toml");
    save_toml(&seed_file, seed);
    BackendConfig::from_toml(&fixture(backend), &seed_file).expect("a backend config")
}

/// The test backend config, of q12, q13 and q14, q12 coupled to both others, with the seed
/// the gate-level jobs run on
pub fn gate_level_config() -> BackendConfig {
    config_of("backend_config.toml", &gate_level_seed())
}

/// The fixtures' hardware config of the dummy clusters
pub fn hardware_config() -> Value {
    load_hardware_config(&fixture("dummy-hardware-config.json")).expect("a hardware config")
}

/// A compiler of the config for the fixtures' hardware
pub fn compiler(config: BackendConfig) -> Compiler {
    Compiler::new(Arc::new(config), hardware_config()).expect("a compiler")
}
