// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! What bounds a check of many circuits

use std::cell::Cell;

use qrace_runner::libs::circuits::{
    CircuitJobParams, MAX_OPERATIONS, QasmCircuit, check_upload, find_faults,
};

use crate::utils::circuits::{gate_level_config, get_qasm};

/// A job that has a circuit so many times
fn get_params(circuits: usize, statements: &str) -> CircuitJobParams {
    let circuit = QasmCircuit::new("test", get_qasm(statements, 1), Some(1));
    CircuitJobParams {
        circuits: vec![circuit; circuits],
        shots: 1,
        meas_level: 2,
        meas_return: "single".to_owned(),
    }
}

#[test]
fn a_check_ends_when_nobody_waits_for_it() {
    let left = Cell::new(2);
    let is_wanted = || left.replace(left.get() - 1) > 0;

    let faults = find_faults(
        &gate_level_config(),
        &get_params(5, "foo $0;"),
        false,
        is_wanted,
    );

    assert_eq!(faults.unwrap().len(), 2);
}

#[test]
fn a_check_of_too_many_faulty_circuits_tells_of_the_first() {
    let faults = find_faults(
        &gate_level_config(),
        &get_params(12, "foo $0;"),
        false,
        || true,
    );

    assert_eq!(faults.unwrap().len(), 10);
}

#[test]
fn a_check_of_too_many_operations_is_refused() {
    let passes = MAX_OPERATIONS / 2;
    let long = format!("for int i in [1:{passes}] {{ rz(1.0) $0; }}\nc[0] = measure $0;");

    let fine = find_faults(&gate_level_config(), &get_params(2, &long), false, || true);
    let refused = find_faults(&gate_level_config(), &get_params(30, &long), false, || true);

    assert_eq!(fine.unwrap(), []);
    let message = "the circuits are too large to check together: check fewer at a time";
    assert_eq!(refused.unwrap_err().to_string(), message);
}

#[test]
fn a_frequency_below_zero_is_named_however_many_circuits_have_it() {
    let below = "defcalgrammar \"openpulse\";\ncal { set_frequency(q12_drive, -1.0); }";
    let params = get_params(12, &format!("{below}\nc[0] = measure $0;"));

    let uploaded = check_upload(&gate_level_config(), &params, true).unwrap_err();
    let checked = find_faults(&gate_level_config(), &params, true, || true);

    assert_eq!(checked.unwrap(), [uploaded]);
}
