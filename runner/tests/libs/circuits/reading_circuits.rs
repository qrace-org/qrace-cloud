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

//! Reading the OpenQASM 3 circuits of gate-level and pulse-level jobs: what the device takes,
//! where their acquisitions go and what their pulses do

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, SQRT_2};

use qrace_control::qasm;
use qrace_control::schedule::{self, Complex64, ConversionOptions, LoopStrategy};
use qrace_runner::libs::circuits;
use qrace_runner::libs::circuits::{
    CircuitReadout, GateNeed, MAX_OPERATIONS, Measurement, NeedKind, PulseOperation, QasmCircuit,
    ReadCircuit, get_reading_config, read_circuit,
};
use qrace_runner::libs::config::device_parameters::RunnerConfig;
use serde_json::Value;

use crate::utils::circuits::{gate_level_config, get_qasm, read};

const DT: f64 = 1e-9;
const NUM_QUBITS: usize = 3;

/// A complex number
fn c(re: f64, im: f64) -> Complex64 {
    Complex64::new(re, im)
}

type Matrix = Vec<Vec<Complex64>>;

/// A matrix of the rows
fn matrix(rows: &[&[Complex64]]) -> Matrix {
    rows.iter().map(|row| row.to_vec()).collect()
}

/// The identity matrix of the size
fn identity(size: usize) -> Matrix {
    (0..size)
        .map(|row| {
            (0..size)
                .map(|column| c(if row == column { 1.0 } else { 0.0 }, 0.0))
                .collect()
        })
        .collect()
}

/// The matrix product of the two
fn product(first: &Matrix, second: &Matrix) -> Matrix {
    let size = first.len();
    (0..size)
        .map(|row| {
            (0..size)
                .map(|column| (0..size).map(|k| first[row][k] * second[k][column]).sum())
                .collect()
        })
        .collect()
}

/// The unit complex number at the angle
fn phase(angle: f64) -> Complex64 {
    c(angle.cos(), angle.sin())
}

/// OpenQASM's U, which defines its single-qubit gates
fn u(theta: f64, phi: f64, lambda: f64) -> Matrix {
    let (cos, sin) = (c((theta / 2.0).cos(), 0.0), c((theta / 2.0).sin(), 0.0));
    matrix(&[
        &[cos, -phase(lambda) * sin],
        &[phase(phi) * sin, phase(phi + lambda) * cos],
    ])
}

/// A 2x2 diagonal matrix
fn diagonal(first: Complex64, second: Complex64) -> Matrix {
    matrix(&[&[first, c(0.0, 0.0)], &[c(0.0, 0.0), second]])
}

/// The matrix of rz
fn rz(theta: f64) -> Matrix {
    diagonal(phase(-theta / 2.0), phase(theta / 2.0))
}

/// The matrix of p
fn p(lambda: f64) -> Matrix {
    diagonal(c(1.0, 0.0), phase(lambda))
}

/// The matrix of rx
fn rx(theta: f64) -> Matrix {
    u(theta, -FRAC_PI_2, FRAC_PI_2)
}

/// The matrix of ry
fn ry(theta: f64) -> Matrix {
    u(theta, 0.0, 0.0)
}

/// The matrix controlled by one more qubit, the first
fn controlled(target: Matrix) -> Matrix {
    let size = target.len();
    let mut result = identity(2 * size);
    for (row, values) in target.iter().enumerate() {
        result[size + row][size..].copy_from_slice(values);
    }
    result
}

/// The matrix of x
fn x() -> Matrix {
    let (o, l) = (c(0.0, 0.0), c(1.0, 0.0));
    matrix(&[&[o, l], &[l, o]])
}

/// The matrix of y
fn y() -> Matrix {
    let o = c(0.0, 0.0);
    matrix(&[&[o, c(0.0, -1.0)], &[c(0.0, 1.0), o]])
}

/// The matrix of z
fn z() -> Matrix {
    diagonal(c(1.0, 0.0), c(-1.0, 0.0))
}

/// The matrix of h
fn h() -> Matrix {
    let v = c(1.0 / SQRT_2, 0.0);
    matrix(&[&[v, v], &[v, -v]])
}

/// The matrix of sx
fn sx() -> Matrix {
    let (a, b) = (c(0.5, 0.5), c(0.5, -0.5));
    matrix(&[&[a, b], &[b, a]])
}

/// The matrix of swap
fn swap() -> Matrix {
    let mut result = identity(4);
    result.swap(1, 2);
    result
}

/// The unitary of a gate's matrix on the qubits, the others left alone, qubit 0 the least
/// significant, its matrix's first qubit the most significant
fn operator(gate: &Matrix, qubits: &[usize]) -> Matrix {
    let size = 1 << NUM_QUBITS;
    let width = qubits.len();
    let mut unitary = vec![vec![c(0.0, 0.0); size]; size];
    #[allow(clippy::needless_range_loop)]
    for column in 0..size {
        let sub_column: usize = qubits
            .iter()
            .enumerate()
            .map(|(position, qubit)| ((column >> qubit) & 1) << (width - 1 - position))
            .sum();
        for (sub_row, values) in gate.iter().enumerate() {
            let mut row = column;
            for (position, qubit) in qubits.iter().enumerate() {
                let bit = (sub_row >> (width - 1 - position)) & 1;
                row = (row & !(1 << qubit)) | (bit << qubit);
            }
            unitary[row][column] += values[sub_column];
        }
    }
    unitary
}

/// The unitary of the Rxy, Rz and CZ gates of a schedule's operations
fn schedule_unitary(operations: &[Value]) -> Matrix {
    let names = ["q12", "q13", "q14"];
    let index = |name: &Value| {
        names
            .iter()
            .position(|other| name == other)
            .expect("a qubit of the device")
    };
    let angle = |gate: &Value, key: &str| gate[key].as_f64().expect("an angle").to_radians();
    let mut unitary = identity(1 << NUM_QUBITS);
    for gate in operations {
        let next = match gate["name"].as_str().expect("a gate's name") {
            "IdlePulse" => continue,
            "CZ" => operator(&controlled(z()), &[index(&gate["qC"]), index(&gate["qT"])]),
            "Rz" => operator(&rz(angle(gate, "theta")), &[index(&gate["qubit"])]),
            "Rxy" => {
                let (theta, phi) = (angle(gate, "theta"), angle(gate, "phi"));
                let cos = c((theta / 2.0).cos(), 0.0);
                let sin = c(0.0, -(theta / 2.0).sin());
                let single = matrix(&[&[cos, sin * phase(-phi)], &[sin * phase(phi), cos]]);
                operator(&single, &[index(&gate["qubit"])])
            }
            other => panic!("{other} has no unitary"),
        };
        unitary = product(&next, &unitary);
    }
    unitary
}

/// Whether the matrices are one gate, a global phase apart
fn is_equal_up_to_phase(first: &Matrix, second: &Matrix) -> bool {
    let overlap: Complex64 = first
        .iter()
        .flatten()
        .zip(second.iter().flatten())
        .map(|(a, b)| a.conj() * b)
        .sum();
    let norm = overlap.re.hypot(overlap.im);
    if norm < 1e-9 {
        return false;
    }
    let phase = overlap / norm;
    first
        .iter()
        .flatten()
        .zip(second.iter().flatten())
        .all(|(a, b)| {
            let difference = a * phase - b;
            difference.re.hypot(difference.im) <= 1e-9 + 1e-5 * b.re.hypot(b.im)
        })
}

/// OpenQASM statements, the textbook matrices of their gates and the qubits of each
type Unitary = (&'static str, Vec<(Matrix, Vec<usize>)>);

/// (statements, classical bits, (qubit, clbit, channel) of each measurement)
type Measured = (&'static str, u64, &'static [(i64, u64, u64)]);

/// Each gate with the matrix it is to be read as
fn unitaries() -> Vec<Unitary> {
    let on = |gate: Matrix, qubits: &[usize]| (gate, qubits.to_vec());
    let scaled = |factor: Complex64, gate: Matrix| -> Matrix {
        gate.iter()
            .map(|row| row.iter().map(|value| factor * value).collect())
            .collect()
    };
    let sx_dagger: Matrix = (0..2)
        .map(|row| (0..2).map(|column| sx()[column][row].conj()).collect())
        .collect();
    vec![
        ("rz(0.7) $0;", vec![on(rz(0.7), &[0])]),
        ("p(-1.2) $1;", vec![on(p(-1.2), &[1])]),
        ("z $0;", vec![on(z(), &[0])]),
        ("s $0;", vec![on(p(FRAC_PI_2), &[0])]),
        ("sdg $1;", vec![on(p(-FRAC_PI_2), &[1])]),
        ("t $0;", vec![on(p(FRAC_PI_4), &[0])]),
        ("tdg $0;", vec![on(p(-FRAC_PI_4), &[0])]),
        ("rx(0.7) $0;", vec![on(rx(0.7), &[0])]),
        ("ry(-0.4) $1;", vec![on(ry(-0.4), &[1])]),
        ("x $0;", vec![on(x(), &[0])]),
        ("y $1;", vec![on(y(), &[1])]),
        ("sx $0;", vec![on(sx(), &[0])]),
        ("id $0;", vec![on(identity(2), &[0])]),
        ("i $0;", vec![on(identity(2), &[0])]),
        ("h $0;", vec![on(h(), &[0])]),
        ("U(0.1, 0.2, 0.3) $1;", vec![on(u(0.1, 0.2, 0.3), &[1])]),
        ("cz $0, $1;", vec![on(controlled(z()), &[0, 1])]),
        ("cx $0, $1;", vec![on(controlled(x()), &[0, 1])]),
        ("cx $1, $0;", vec![on(controlled(x()), &[1, 0])]),
        ("swap $0, $1;", vec![on(swap(), &[0, 1])]),
        ("cy $0, $1;", vec![on(controlled(y()), &[0, 1])]),
        ("cp(0.4) $0, $1;", vec![on(controlled(p(0.4)), &[0, 1])]),
        ("cphase(0.4) $1, $0;", vec![on(controlled(p(0.4)), &[1, 0])]),
        ("crx(0.4) $0, $1;", vec![on(controlled(rx(0.4)), &[0, 1])]),
        ("cry(0.4) $1, $0;", vec![on(controlled(ry(0.4)), &[1, 0])]),
        ("crz(0.4) $1, $0;", vec![on(controlled(rz(0.4)), &[1, 0])]),
        ("ch $0, $1;", vec![on(controlled(h()), &[0, 1])]),
        (
            "ccx $0, $1, $2;",
            vec![on(controlled(controlled(x())), &[0, 1, 2])],
        ),
        (
            "cswap $2, $0, $1;",
            vec![on(controlled(swap()), &[2, 0, 1])],
        ),
        (
            "cu(0.1, 0.2, 0.3, 0.4) $0, $1;",
            vec![on(
                controlled(scaled(phase(0.4), u(0.1, 0.2, 0.3))),
                &[0, 1],
            )],
        ),
        ("u2(0.2, 0.3) $0;", vec![on(u(FRAC_PI_2, 0.2, 0.3), &[0])]),
        (
            "rx(-pi/2) $0; rz(-pi/2) $0; cz $0, $1; rz(pi/2) $1; sx $1;",
            vec![
                on(rx(-FRAC_PI_2), &[0]),
                on(rz(-FRAC_PI_2), &[0]),
                on(controlled(z()), &[0, 1]),
                on(rz(FRAC_PI_2), &[1]),
                on(sx(), &[1]),
            ],
        ),
        (
            "rz(2 * π / 8 - sin(0.5) ** 2) $0;",
            vec![on(rz(FRAC_PI_4 - 0.5f64.sin().powi(2)), &[0])],
        ),
        (
            "gate sxdg _q { s _q; h _q; s _q; }\nsxdg $1;",
            vec![on(sx_dagger, &[1])],
        ),
        (
            "gate entangle _a, _b { h _a; cx _a, _b; rz(0.3) _b; }\nentangle $1, $0;",
            vec![
                on(h(), &[1]),
                on(controlled(x()), &[1, 0]),
                on(rz(0.3), &[0]),
            ],
        ),
        (
            "gate twice(theta) _q { rz(theta) _q; rz(theta) _q; gphase(theta); }\ntwice(0.2) $0;",
            vec![on(rz(0.4), &[0])],
        ),
        (
            "qubit[2] q;\nh q[1];\ncx q[1], q[0];",
            vec![on(h(), &[1]), on(controlled(x()), &[1, 0])],
        ),
        ("qubit[2] q;\nx q;", vec![on(x(), &[0]), on(x(), &[1])]),
    ]
}

#[test]
fn the_gates_make_the_circuit_unitary() {
    let config = gate_level_config();
    let device = &config.device_config;
    let couplings: Vec<(i64, i64)> = device
        .qubit_ids_coupler_map()
        .into_iter()
        .map(|(pair, _)| pair)
        .collect();
    let reading = get_reading_config(&device.qubit_numbers(), &couplings, &[]).unwrap();
    let cases = unitaries();
    assert_eq!(cases.len(), 38);
    for (statements, matrices) in cases {
        let program = qasm::parse(&get_qasm(statements, 0)).unwrap();
        let mut options = ConversionOptions::default();
        options.device = Some(qrace_control::schedule::QuantumDevice::clone(&reading));
        options.loop_strategy = Some(LoopStrategy::Unrolled);
        let converted = schedule::convert_to_schedule_with(&program, &options).unwrap();
        let document = serde_json::to_value(&converted).unwrap();

        let mut expected = identity(1 << NUM_QUBITS);
        for (gate, qubits) in &matrices {
            expected = product(&operator(gate, qubits), &expected);
        }
        let unitary = schedule_unitary(document["operations"].as_array().unwrap());
        assert!(is_equal_up_to_phase(&unitary, &expected), "{statements}");
    }
}

/// A qubit measured into a classical bit
fn measured(qubit_id: i64, clbit: u64) -> Measurement {
    Measurement { qubit_id, clbit }
}

/// A calibrated pulse needed of the qubits
fn need(kind: NeedKind, qubit_ids: &[i64]) -> GateNeed {
    GateNeed {
        kind,
        qubit_ids: qubit_ids.to_vec(),
    }
}

#[test]
fn measurements_are_acquired_on_channels_in_order() {
    let config = gate_level_config();
    let cases: [Measured; 7] = [
        ("x $0;\nc[0] = measure $0;", 1, &[(0, 0, 0)]),
        ("x $1;\nc[0] = measure $1;", 1, &[(1, 0, 0)]),
        (
            "c[1] = measure $0;\nc[0] = measure $1;",
            2,
            &[(0, 1, 0), (1, 0, 1)],
        ),
        (
            "c[0] = measure $0;\nc[0] = measure $0;",
            1,
            &[(0, 0, 0), (0, 0, 1)],
        ),
        ("c[0] = measure $2;", 3, &[(2, 0, 0)]),
        ("measure $1 -> c[0];", 1, &[(1, 0, 0)]),
        ("qubit[2] q;\nc = measure q;", 2, &[(0, 0, 0), (1, 1, 1)]),
    ];
    for (statements, num_clbits, expected) in cases {
        let got = read(&config, statements, num_clbits).unwrap();

        let measurements = expected
            .iter()
            .map(|&(qubit, clbit, _)| measured(12 + qubit, clbit))
            .collect();
        let readout = CircuitReadout {
            name: "test".to_owned(),
            num_clbits,
            measurements,
        };
        assert_eq!(got.readout, readout, "{statements}");
        let labels: Vec<String> = expected.iter().map(|e| format!("m[{}]", e.2)).collect();
        assert_eq!(got.labels, labels, "{statements}");
    }
}

#[test]
fn physical_qubits_keep_their_index() {
    let got = read(&gate_level_config(), "x $2;\nc[0] = measure $2;", 1).unwrap();

    assert_eq!(got.readout.measurements, [measured(14, 0)]);
    assert_eq!(
        got.needs,
        [need(NeedKind::Drive, &[14]), need(NeedKind::Read, &[14])]
    );
}

#[test]
fn registers_are_numbered_in_the_order_they_are_declared_in() {
    let got = read(
        &gate_level_config(),
        "qubit[1] a;\nqubit[2] b;\nbit d;\nbit[2] e;\ne[1] = measure b[1];\nd = measure a[0];",
        0,
    )
    .unwrap();

    let readout = CircuitReadout {
        name: "test".to_owned(),
        num_clbits: 3,
        measurements: vec![measured(14, 2), measured(12, 0)],
    };
    assert_eq!(got.readout, readout);
}

#[test]
fn readout_round_trips_through_its_document() {
    let readout = CircuitReadout {
        name: "bell".to_owned(),
        num_clbits: 2,
        measurements: vec![measured(12, 1), measured(13, 0)],
    };

    let document = serde_json::to_value(&readout).unwrap();

    assert_eq!(
        document,
        serde_json::json!({"name": "bell", "num_clbits": 2, "measurements": [[12, 1], [13, 0]]})
    );
    assert_eq!(
        serde_json::from_value::<CircuitReadout>(document).unwrap(),
        readout
    );
}

#[test]
fn what_the_device_does_not_take_is_refused() {
    let config = gate_level_config();
    let too_long = format!("for int i in [0:{MAX_OPERATIONS}] {{ x $0; }}");
    let too_many = format!("more than {MAX_OPERATIONS} operations");
    let cases = [
        (
            "c[0] = measure $0;\nif (c[0]) { x $0; }",
            "qrace-control refuses the circuit: an 'if' on 'c[0]' needs the measurement",
        ),
        ("ccz $0, $1, $2;", "gate ccz is not supported"),
        (
            "gate loop _q { loop _q; }\nloop $0;",
            "gate loop is not supported",
        ),
        (
            "input float theta;\nrz(theta) $0;",
            "inputs and outputs are not supported",
        ),
        (
            "measure $0;",
            "a measurement that keeps no result is not supported",
        ),
        (
            "def f(qubit q) -> bit { bit b = measure q; return b; }\nc[0] = f($0);",
            "a measurement that keeps no result is not supported",
        ),
        (
            "c[0] = measure $0;\nc[0] = false;",
            "an assignment to a classical bit",
        ),
        (
            "bit d;\nc[0] = measure $0;\nd = c[0];",
            "an assignment to a classical bit",
        ),
        (
            "include \"other.inc\";\nx $0;",
            "the file other.inc is included, but was not sent with the circuit",
        ),
        ("cz $1, $2;", "qubits q13 and q14 have no coupler"),
        (
            "c[1] = measure $0;",
            "classical bit c is indexed by other than one number",
        ),
        ("h q;", "qubit q is not declared"),
        ("rz(k) $0;", "gate rz has a parameter that is not a number"),
        (too_long.as_str(), too_many.as_str()),
        ("while (true) { }", "qrace-control refuses the circuit"),
        ("cz $0, $0;", "qubits q12 and q12 have no coupler"),
        ("cx $1, $1;", "qubits q13 and q13 have no coupler"),
        (
            "rz(1 / 0) $0;",
            "gate rz has a parameter that cannot be computed: division",
        ),
        (
            "float a = 1 / 0;",
            "an expression cannot be computed: division by zero",
        ),
        ("d = measure $0;", "classical bit d is not declared"),
        (
            "qubit[2] q;\nc = measure q;",
            "a measurement of 2 qubits into 1 classical",
        ),
        (
            "delay[5] $0;",
            "a duration of other than a number and a unit",
        ),
    ];
    for (statements, message) in cases {
        let error = read(&config, statements, 1).expect_err(statements);

        assert!(error.contains(message), "{statements}: {error}");
    }
}

#[test]
fn control_flow_modifiers_and_subroutines_are_taken() {
    let config = gate_level_config();
    for statements in [
        "for int i in [0:2] { x $0; }",
        "int n = 0;\nwhile (n < 2) { x $0; n += 1; }",
        "const int n = 1;\nif (n == 1) { x $0; } else { x $0; x $0; }",
        "switch (2) { case 1 { x $0; x $0; } default { x $0; } }",
        "def twice(qubit q) { x q; x q; }\ntwice($0);",
        "inv @ x $0;",
        "pow(3) @ x $0;",
        "include \"qelib1.inc\";\nx $0;",
        "let a = $0;\nx a;",
    ] {
        let got = read(&config, &format!("{statements}\nc[0] = measure $0;"), 1).unwrap();

        assert_eq!(got.readout.measurements, [measured(12, 0)], "{statements}");
        assert_eq!(got.needs.last(), Some(&need(NeedKind::Read, &[12])));
    }
}

#[test]
fn a_loop_of_measurements_is_acquired_pass_by_pass() {
    let statements = "for int i in [0:1] { c[i] = measure $0; }";

    let got = read(&gate_level_config(), statements, 2).unwrap();

    assert_eq!(got.readout.measurements, [measured(12, 0), measured(12, 1)]);
}

#[test]
fn a_controlled_gate_needs_its_coupler() {
    let got = read(&gate_level_config(), "ctrl @ x $0, $1;", 0).unwrap();

    assert!(got.needs.contains(&need(NeedKind::Coupler, &[12, 13])));
}

#[test]
fn a_gate_of_the_wrong_arity_is_refused_saying_what_it_takes() {
    let config = gate_level_config();
    let cases = [
        (
            "rx $0;",
            "gate rx takes 1 parameter and 1 qubit, but got 0 parameters",
        ),
        (
            "x(0.5) $0;",
            "gate x takes 0 parameters and 1 qubit, but got 1 parameter",
        ),
        (
            "cx $0;",
            "gate cx takes 0 parameters and 2 qubits, but got 1 qubit",
        ),
        (
            "cx(0.1) $0;",
            "gate cx takes 0 parameters and 2 qubits, but got 1 parameter and 1 qubit",
        ),
        (
            "U(0.1, 0.2) $0;",
            "gate U takes 3 parameters and 1 qubit, but got 2 parameters",
        ),
        (
            "cp $0, $1;",
            "gate cp takes 1 parameter and 2 qubits, but got 0 parameters",
        ),
        (
            "gate g(a) q { rx(a) q; }\ng $0;",
            "gate g takes 1 parameter and 1 qubit, but got 0 parameters",
        ),
        (
            "defcalgrammar \"openpulse\";\ndefcal pulse(angle a) $0 { }\npulse $0;",
            "gate pulse takes 1 parameter and 1 qubit, but got 0 parameters",
        ),
    ];
    for (statements, message) in cases {
        let error = read(&config, &format!("{statements}\nc[0] = measure $0;"), 1);

        assert_eq!(error.expect_err(statements), message);
    }
}

#[test]
fn circuit_whose_clbits_differ_from_its_qasm_is_refused() {
    let circuit = QasmCircuit::new("test", get_qasm("c[0] = measure $0;", 1), Some(2));

    let error = read_circuit(&circuit, &gate_level_config()).unwrap_err();

    assert!(error.to_string().contains("declares 2 classical bits"));
}

#[test]
fn circuit_without_num_clbits_has_those_its_qasm_declares() {
    let circuit = QasmCircuit::new("test", get_qasm("c[0] = measure $0;", 3), None);

    let got = read_circuit(&circuit, &gate_level_config()).unwrap();

    assert_eq!(got.readout.num_clbits, 3);
}

#[test]
fn invalid_qasm_is_refused_naming_where_its_error_is() {
    let config = gate_level_config();
    let cases = [
        (
            "OPENQASM 3.0;\nqubit[2] q;\nh q[0]\ncx q[0], q[1];",
            "line 4, column 0: expected ';' after a gate, found 'cx'",
            4,
            0,
        ),
        (
            "OPENQASM 3.0;\ndefcalgrammar \"openpulse\";\ncal { play( }\n",
            "line 3, column 12: expected an expression, found the end of the calibration",
            3,
            12,
        ),
    ];
    for (qasm, message, line, column) in cases {
        let circuit = QasmCircuit::new("broken", qasm, Some(0));

        let error = read_circuit(&circuit, &config).unwrap_err();

        let circuits::CircuitError::Unsupported(refusal) = error else {
            panic!("{error}");
        };
        assert_eq!(
            refusal.message,
            format!("circuit broken is not valid OpenQASM 3: {message}")
        );
        assert_eq!((refusal.line, refusal.column), (Some(line), Some(column)));
    }
}

#[test]
fn a_circuit_is_refused_naming_where_its_fault_is() {
    let config = gate_level_config();
    for (statements, message, line, column) in [
        ("x $0;\n foo $0;", "gate foo is not supported", 2, 1),
        ("rz $0;", "gate rz takes 1 parameter and 1 qubit", 1, 0),
        ("rz(1 / 0) $0;", "gate rz has a parameter that cannot", 1, 3),
        ("x $0;\ncz $1, $2;", "qubits q13 and q14 have no", 2, 0),
        ("x $0;\ncx $1, $2;", "qubits q13 and q14 have no", 2, 0),
        ("x $0;\nx $7;", "has 8 qubits, but the device has", 2, 2),
        ("qubit[2] a;\nqubit[9] b;", "has 11 qubits, but the", 2, 0),
        ("bit[1 / 0] c;", "an expression cannot be computed", 1, 3),
    ] {
        let circuit = QasmCircuit::new("faulty", statements, None);

        let error = read_circuit(&circuit, &config).unwrap_err();

        let circuits::CircuitError::Unsupported(refusal) = error else {
            panic!("{error}");
        };
        assert!(refusal.message.contains(message), "{}", refusal.message);
        let place = (refusal.line, refusal.column);
        assert_eq!(place, (Some(line), Some(column)), "{statements}");
    }
}

/// Reads the statements, after a defcalgrammar of openpulse
fn read_pulses(
    config: &RunnerConfig,
    statements: &str,
    num_clbits: u64,
) -> Result<ReadCircuit, String> {
    read(
        config,
        &format!("defcalgrammar \"openpulse\";\n{statements}"),
        num_clbits,
    )
}

/// What the read circuit does on the frames
fn operations(got: &ReadCircuit) -> &[PulseOperation] {
    &got.pulses.as_ref().expect("pulses").operations
}

/// Asserts the two are within a millionth of each other
fn approx(got: f64, expected: f64) {
    let tolerance = (1e-6 * expected.abs()).max(1e-12);
    assert!(
        (got - expected).abs() <= tolerance,
        "{got} is not {expected}"
    );
}

/// The frame, samples, peak and energy of a play
fn play(op: &PulseOperation) -> (&str, u64, f64, f64) {
    let PulseOperation::Play {
        frame,
        num_samples,
        peak,
        energy,
    } = op
    else {
        panic!("{op:?} is not a play");
    };
    (frame, *num_samples, *peak, *energy)
}

#[test]
fn waveform_generators_are_sampled_at_the_middle_of_each_sample_time() {
    let config = gate_level_config();
    let d = 40e-9;
    let sampled = |sample: &dyn Fn(f64) -> Complex64| -> Vec<Complex64> {
        (0..40).map(|k| sample((k as f64 + 0.5) * DT)).collect()
    };
    let gauss = |t: f64, sigma: f64| (-((t - d / 2.0).powi(2)) / (2.0 * sigma * sigma)).exp();
    let cases = [
        ("constant(0.2, 40ns)", sampled(&|_| c(0.2, 0.0))),
        (
            "gaussian(0.5, 40ns, 10ns)",
            sampled(&|t| c(0.5 * gauss(t, 1e-8), 0.0)),
        ),
        (
            "sech(0.5im, 40ns, 10ns)",
            sampled(&|t| c(0.0, 0.5 / ((t - d / 2.0) / 1e-8).cosh())),
        ),
        (
            "gaussian_square(0.4, 40ns, 20ns, 4ns)",
            sampled(&|t| {
                let beyond = ((t - d / 2.0).abs() - 1e-8).max(0.0);
                c(0.4 * (-beyond.powi(2) / (2.0 * 4e-9f64.powi(2))).exp(), 0.0)
            }),
        ),
        (
            "drag(0.5, 40ns, 10ns, 2e-9)",
            sampled(&|t| {
                c(0.5 * gauss(t, 1e-8), 0.0) * c(1.0, -2e-9 * (t - d / 2.0) / 1e-8f64.powi(2))
            }),
        ),
        (
            "sine(0.3, 40ns, 50e6, pi/2)",
            sampled(&|t| c(0.3 * (2.0 * PI * 50e6 * t + FRAC_PI_2).sin(), 0.0)),
        ),
    ];
    for (waveform, expected) in cases {
        let statements = format!("cal {{ play(q12_drive, {waveform}); }}");

        let got = read_pulses(&config, &statements, 1).unwrap();

        let [op] = operations(&got) else {
            panic!("{waveform}: {:?}", operations(&got));
        };
        let (frame, num_samples, peak, energy) = play(op);
        assert_eq!((frame, num_samples), ("q12_drive", 40));
        let magnitudes: Vec<f64> = expected.iter().map(|s| s.re.hypot(s.im)).collect();
        approx(peak, magnitudes.iter().copied().fold(0.0, f64::max));
        approx(energy, magnitudes.iter().map(|m| m * m).sum::<f64>() * DT);
    }
}

#[test]
fn waveforms_may_be_declared_or_be_arrays_of_samples() {
    let got = read_pulses(
        &gate_level_config(),
        "cal {\n    waveform pulse = constant(0.1, 3dt);\n    play(q12_drive, pulse);\n    \
         waveform samples = {0.1, 0.2im, -0.3};\n    play(q12_q13_coupler, samples);\n}",
        1,
    )
    .unwrap();

    let [first, second] = operations(&got) else {
        panic!("{:?}", operations(&got));
    };
    let (frame, num_samples, peak, _) = play(first);
    assert_eq!((frame, num_samples, peak), ("q12_drive", 3, 0.1));
    let (frame, num_samples, peak, energy) = play(second);
    assert_eq!((frame, num_samples), ("q12_q13_coupler", 3));
    approx(peak, 0.3);
    approx(energy, 0.14 * DT);
}

/// A use of a frame that neither plays nor captures
fn frame_use(frame: &str) -> PulseOperation {
    PulseOperation::FrameUse {
        frame: frame.to_owned(),
    }
}

#[test]
fn frame_instructions_are_the_uses_of_their_frames() {
    let got = read_pulses(
        &gate_level_config(),
        "cal {\n    shift_phase(q12_drive, pi/2);\n    shift_frequency(q12_readout, -1e6);\n    \
         delay[100ns] q12_drive, q12_readout;\n    barrier q12_drive, q12_readout;\n}",
        1,
    )
    .unwrap();

    assert!(operations(&got).contains(&frame_use("q12_drive")));
    let settings: Vec<(&str, f64)> = operations(&got)
        .iter()
        .filter_map(|op| match op {
            PulseOperation::FrequencySetting { frame, frequency } => {
                Some((frame.as_str(), *frequency))
            }
            _ => None,
        })
        .collect();
    let (frame, last) = *settings.last().unwrap();
    assert_eq!(frame, "q12_readout");
    approx(last, settings[0].1 - 1e6);
    approx(got.pulses.unwrap().duration, 100e-9);
}

#[test]
fn the_pulse_blocks_of_a_shot_last_their_longest_frames() {
    let config = gate_level_config();
    let cases = [
        // each block its longest frame, one after the other
        (
            "cal { play(q12_drive, constant(0.1, 3dt)); delay[5dt] q12_drive; \
             play(q12_readout, constant(0.1, 7dt)); }\n\
             cal { c[0] = capture_v1(q12_readout, 1.001us); }",
            8e-9 + 1.001e-6,
        ),
        // a barrier lines its frames up
        (
            "cal { play(q12_drive, constant(0.1, 3dt)); barrier q12_drive, q12_readout; \
             play(q12_readout, constant(0.1, 7dt)); }",
            10e-9,
        ),
        // and one of none, every frame of the block, as it is played
        (
            "cal { delay[5dt] q12_drive; barrier; c[0] = capture_v1(q13_readout, 5dt); }",
            10e-9,
        ),
        // a defcal is a block each time its gate is used
        (
            "defcal x $0 { play(q12_drive, constant(0.1, 4dt)); }\nfor int i in [0:2] { x $0; }",
            12e-9,
        ),
    ];
    for (statements, duration) in cases {
        let got = read_pulses(&config, statements, 1).unwrap();

        let got = got.pulses.unwrap().duration;
        assert!((got - duration).abs() <= 1e-15, "{statements}: {got}");
    }
}

/// A capture goes to the classical bit it is assigned to, on the channel after the measurements
/// before it, and is read out as a measurement of its frame's qubit
#[test]
fn a_capture_is_acquired_into_its_bit_on_the_next_channel() {
    let got = read_pulses(
        &gate_level_config(),
        "c[1] = measure $0;\ncal {\n    play(q13_readout, constant(0.2, 1us));\n    \
         c[0] = capture_v1(q13_readout, 800ns);\n}",
        2,
    )
    .unwrap();

    let Some(PulseOperation::Capture { frame, duration }) = operations(&got).last() else {
        panic!("{:?}", operations(&got));
    };
    assert_eq!(frame, "q13_readout");
    approx(*duration, 800e-9);
    assert_eq!(got.labels, ["m[0]", "p[0]"]);
    assert_eq!(got.readout.measurements, [measured(12, 1), measured(13, 0)]);
}

#[test]
fn a_defcal_replaces_the_gate_on_its_qubits_alone() {
    let got = read_pulses(
        &gate_level_config(),
        "defcal x $0 { play(q12_drive, constant(0.3, 4dt)); }\nx $0;\nx $1;",
        1,
    )
    .unwrap();

    let [op] = operations(&got) else {
        panic!("{:?}", operations(&got));
    };
    let (frame, num_samples, peak, energy) = play(op);
    assert_eq!((frame, num_samples, peak), ("q12_drive", 4, 0.3));
    approx(energy, 4.0 * 0.3 * 0.3 * DT);
    assert_eq!(got.needs, [need(NeedKind::Drive, &[13])]);
}

#[test]
fn a_defcal_takes_its_parameters_by_name() {
    let got = read_pulses(
        &gate_level_config(),
        "defcal rx(angle[20] theta) $0 { play(q12_drive, constant(theta / pi, 4dt)); }\n\
         rx(pi/2) $0;",
        1,
    )
    .unwrap();

    approx(play(&operations(&got)[0]).2, 0.5);
}

#[test]
fn a_defcal_of_a_number_matches_that_parameter_alone() {
    let got = read_pulses(
        &gate_level_config(),
        "defcal rz(pi/2) $0 { shift_phase(q12_drive, -pi/2); }\nrz(pi/2) $0;\nrz(0.3) $0;",
        1,
    )
    .unwrap();

    assert_eq!(operations(&got), [frame_use("q12_drive")]);
    assert_eq!(got.needs, [need(NeedKind::Drive, &[12])]);
}

#[test]
fn what_has_no_pulse_operations_is_refused() {
    let config = gate_level_config();
    let cases = [
        (
            "cal { play(q12_flux, constant(0.1, 4dt)); }",
            "q12_flux is not a frame",
        ),
        (
            "cal { frame f = newframe(q12_drive, 5e9, 0); }",
            "frames other than the device's are not supported",
        ),
        (
            "cal { play(q12_drive, constant(1.5, 4dt)); }",
            "magnitude beyond 1",
        ),
        (
            "cal { play(q12_drive, triangle(0.1, 4dt)); }",
            "waveform triangle is not",
        ),
        (
            "cal { play(q12_drive, gaussian(0.1, 4dt)); }",
            "waveform gaussian takes 3 arguments",
        ),
        (
            "cal { play(q12_drive, constant(0.1, 0dt)); }",
            "a waveform of no samples is not supported",
        ),
        (
            "cal { extern foo(duration) -> waveform; }",
            "extern foo is not supported",
        ),
        (
            "cal { capture_v1(q12_readout, 1us); }",
            "keeps no result is not supported",
        ),
        (
            "cal { c[0] = capture_v1(q12_drive, 1us); }",
            "takes a readout frame",
        ),
        (
            "cal { c[0] = capture_v2(q12_readout, 1us); }",
            "only a capture, as capture_v1",
        ),
        (
            "cal { c[0] = capture_v3(q12_readout, 1us); }",
            "only a capture, as capture_v1",
        ),
        ("qubit q;\ndefcal x q { }", "of other than physical qubits"),
        (
            "cal { d = capture_v1(q12_readout, 1us); }",
            "assigned to one declared",
        ),
        (
            "cal { shift_phase(q12_drive); }",
            "shift_phase takes a frame and one",
        ),
        (
            "cal { c[0] = capture_v1(q12_readout); }",
            "takes a readout frame",
        ),
        (
            "cal { foo(q12_drive, 1); }",
            "foo in a pulse-level block is not",
        ),
        (
            "defcal measure $0 -> bit { }",
            "a defcal with a result, as of measure, is not supported",
        ),
        (
            "defcal reset $0 { }\nreset $0;",
            "a defcal of reset is not supported",
        ),
    ];
    for (statements, message) in cases {
        let error = read_pulses(&config, statements, 1).expect_err(statements);

        assert!(error.contains(message), "{statements}: {error}");
    }
}

/// The device's limits are what refuse it, so it has to be among the pulses
#[test]
fn a_frame_that_is_not_calibrated_is_used_though_it_plays_nothing() {
    let mut config = gate_level_config();
    config.calibration_config = None;
    for (statement, frames) in [
        ("delay[100ns] q14_drive;", vec!["q14_drive"]),
        ("barrier q14_drive;", vec!["q14_drive"]),
        (
            "barrier q14_drive, q12_drive;",
            vec!["q14_drive", "q12_drive"],
        ),
    ] {
        let got = read_pulses(&config, &format!("cal {{ {statement} }}"), 1).unwrap();

        assert_eq!(got.frames, frames);
        for frame in frames {
            assert!(operations(&got).contains(&frame_use(frame)), "{frame}");
        }
    }
}

const NOT_A_DURATION: &str = "a duration of other than a number and a unit is not supported";
const NOT_ONE_BIT: &str = "a capture is assigned to one declared classical bit";
const NOT_CAPTURE: &str = "only a capture, as capture_v1, may be assigned in a pulse-level block";

/// What the runner said before qrace-control read its circuits, word for word
#[test]
fn a_refusal_says_what_it_did_before() {
    let config = gate_level_config();
    let cases = [
        ("ccx $0, $0, $1;", "qubits q12 and q12 have no coupler"),
        (
            "gate g a, b { cz a, b; }\ng $0, $0;",
            "qubits q12 and q12 have no coupler",
        ),
        (
            "rz(sin(1, 2)) $0;",
            "gate rz has a parameter that is not a number",
        ),
        (
            "rz(1.0 + true) $0;",
            "gate rz has a parameter that is not a number",
        ),
        (
            "cal { play(q12_drive, w); }",
            "waveform Identifier is not supported",
        ),
        (
            "cal { play(q12_drive, 0.5); }",
            "waveform FloatLiteral is not supported",
        ),
        (
            "cal { play(q12_drive, -1); }",
            "waveform UnaryExpression is not supported",
        ),
        (
            "qubit q;\nx q[3];",
            "qubit q is indexed by other than one number of its own",
        ),
        (
            "bit d;\nd[1] = measure $0;",
            "classical bit d is indexed by other than one number of its own",
        ),
        ("d = measure $0;", "classical bit d is not declared"),
        ("qubit[k] q;", "Identifier is not a number"),
        (
            "let a = $0;\nlet b = a ++ $1;\nlet e = b ++ $2;\ncz b, e;",
            "a gate on registers of different sizes is not supported",
        ),
        (
            "cal { capture_v0(q12_readout, 1us); }",
            "capture_v0 in a pulse-level block is not supported",
        ),
        (
            "cal { c[0] = play(q12_drive, constant(0.1, 4dt)); }",
            NOT_CAPTURE,
        ),
        ("cal { c[0] = shift_phase(q12_drive, 1.0); }", NOT_CAPTURE),
        ("cal { delay[k] q12_drive; }", NOT_A_DURATION),
        ("cal { play(q12_drive, constant(0.1, k)); }", NOT_A_DURATION),
        ("cal { c[0] = capture_v1(q12_readout, k); }", NOT_A_DURATION),
        (
            "cal { play(q12_drive, constant(k, 4dt)); }",
            "Identifier is not a number",
        ),
        (
            "cal { shift_phase(q12_drive, k); }",
            "Identifier is not a number",
        ),
        ("cal { d = capture_v1(q12_readout, 1us); }", NOT_ONE_BIT),
        ("cal { c = capture_v1(q12_readout, 1us); }", NOT_ONE_BIT),
        ("cal { c[5] = capture_v1(q12_readout, 1us); }", NOT_ONE_BIT),
        (
            "bit d;\ncal { d[1] = capture_v1(q12_readout, 1us); }",
            NOT_ONE_BIT,
        ),
    ];
    for (statements, message) in cases {
        let error = read_pulses(&config, statements, 2);

        assert_eq!(error.expect_err(statements), message, "{statements}");
    }
}

#[test]
fn what_is_in_no_register_is_indexed_as_a_register_of_one() {
    let config = gate_level_config();
    for statements in [
        "qubit q;\nx q[0];\nc[0] = measure q[0];",
        "qubit q;\nx q[-1];\nc[0] = measure q[-1];",
        "bit d;\nx $0;\nd[0] = measure $0;",
        "bit d;\nx $0;\nd[-1] = measure $0;",
        "bit d;\nx $0;\ncal { d[0] = capture_v1(q12_readout, 1us); }",
    ] {
        // a circuit of its own bit d declares no register c
        let num_clbits = u64::from(!statements.contains("bit d;"));

        let got = read_pulses(&config, statements, num_clbits).unwrap();

        assert_eq!(got.readout.measurements, [measured(12, 0)], "{statements}");
    }
}

#[test]
fn a_frequency_below_0_is_left_for_the_limits_to_refuse() {
    let config = gate_level_config();
    for statement in [
        "set_frequency(q12_drive, -1.0);",
        "shift_frequency(q12_drive, -60e9);",
    ] {
        let got = read_pulses(&config, &format!("cal {{ {statement} }}"), 1).unwrap();

        let [PulseOperation::FrequencySetting { frame, frequency }] = operations(&got) else {
            panic!("{:?}", operations(&got));
        };
        assert!(frame == "q12_drive" && *frequency < 0.0);
        assert_eq!(
            got.refusal.as_deref(),
            Some("qrace-control refuses the circuit: the frequency of a frame is 0 Hz or more")
        );
    }
}

#[test]
fn a_calibration_grammar_other_than_openpulse_is_refused() {
    let qasm = "OPENQASM 3.0;\ndefcalgrammar \"other\";\nqubit q;";
    let circuit = QasmCircuit::new("test", qasm, Some(0));

    let error = read_circuit(&circuit, &gate_level_config()).unwrap_err();

    assert!(error.to_string().contains("calibration grammar other"));
}
