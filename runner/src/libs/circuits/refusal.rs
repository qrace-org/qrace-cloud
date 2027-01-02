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

//! Why a circuit is not taken, in the words the device's users have been told it in

use qrace_control::{Detail, Error, Position, ValueFault};

/// The calls of a calibration that act on a frame, each taking it and one argument
const FRAME_INSTRUCTIONS: [&str; 5] = [
    "play",
    "shift_phase",
    "set_phase",
    "shift_frequency",
    "set_frequency",
];
const FRAME_NAMES: &str = "q12_drive, q12_readout and q12_q13_coupler";
const CAPTURE_USAGE: &str = "capture_v1(q12_readout, 2us)";
pub(crate) const NOT_CAPTURE_V1: &str =
    "only a capture, as capture_v1, may be assigned in a pulse-level block";
pub(crate) const NOT_A_NUMBER: &str = "Identifier is not a number";

/// A circuit the device does not take, with the reason
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub message: String,
    /// the line of what is wrong in the circuit's program, from 1, if its place is known
    pub line: Option<u32>,
    /// the column of that line, from 0
    pub column: Option<u32>,
}

/// Why a circuit was not read or compiled
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CircuitError {
    /// what the Python backend raises as `UnsupportedCircuitError`
    #[error("{}", .0.message)]
    Unsupported(Refusal),
    /// what it raises as another exception, which its API answers with 500 and its worker
    /// fails a job for with "unexpected error during execution"
    #[error("{0}")]
    Internal(String),
}

impl Refusal {
    /// A refusal of no known place in the circuit
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            line: None,
            column: None,
        }
    }

    /// A refusal at a place that qrace-control gives, if it gives one
    pub(crate) fn at(position: Option<Position>, message: impl Into<String>) -> Self {
        Self {
            line: position.map(|position| position.line),
            // qrace-control counts columns from 1, the job's errors from 0
            column: position.map(|position| position.column.saturating_sub(1)),
            ..Self::new(message)
        }
    }
}

impl CircuitError {
    /// The error of a circuit the device does not take, saying why
    pub(crate) fn unsupported(message: impl Into<String>) -> Self {
        Self::Unsupported(Refusal::new(message))
    }

    /// The error of a circuit the device does not take, at the place of qrace-control's error
    pub(crate) fn unsupported_at(error: &Error, message: impl Into<String>) -> Self {
        Self::Unsupported(Refusal::at(error.position, message))
    }
}

/// The wording of what qrace-control refuses a circuit for; none where the device's users have
/// not been told it
pub(crate) fn get_refusal(detail: &Detail) -> Option<String> {
    Some(match detail {
        Detail::UncoupledQubits {
            qubits: [first, second],
            ..
        } => format!("qubits {first} and {second} have no coupler"),
        Detail::RepeatedQubit { qubit, .. } => {
            format!("qubits {qubit} and {qubit} have no coupler")
        }
        Detail::GateArity {
            gate,
            takes_arguments,
            takes_qubits,
            given_arguments,
            given_qubits,
        } => get_arity_refusal(
            gate,
            [*takes_arguments, *takes_qubits],
            [*given_arguments, *given_qubits],
        ),
        Detail::UnknownGate { name } => format!("gate {name} is not supported"),
        Detail::NoCalibration { gate, .. } => format!("gate {gate} is not supported"),
        Detail::Computation { fault, gate: None } => {
            let reason = describe_value_fault(*fault)?;
            format!("an expression cannot be computed: {reason}")
        }
        Detail::Computation {
            fault,
            gate: Some(gate),
        } => {
            let reason = describe_value_fault(*fault)?;
            format!("gate {gate} has a parameter that cannot be computed: {reason}")
        }
        Detail::NotANumber { gate }
        | Detail::UnknownValue {
            gate: Some(gate), ..
        }
        | Detail::MeasuredValue {
            gate: Some(gate), ..
        } => format!("gate {gate} has a parameter that is not a number"),
        Detail::UnknownValue {
            is_duration: true, ..
        }
        | Detail::NotADuration {} => {
            "a duration of other than a number and a unit is not supported".to_owned()
        }
        Detail::UnknownValue {
            function: Some(_), ..
        } => NOT_A_NUMBER.to_owned(),
        Detail::NotAWaveform { found, .. } => {
            format!("waveform {} is not supported", get_node_type(found))
        }
        Detail::IndexOutOfRange {
            of_capture: true, ..
        }
        | Detail::NotARegister {
            of_capture: true, ..
        }
        | Detail::UndeclaredBit {
            of_capture: true, ..
        }
        | Detail::CaptureTarget { .. } => {
            "a capture is assigned to one declared classical bit".to_owned()
        }
        Detail::IndexOutOfRange {
            name: Some(name),
            is_of_bits,
            ..
        }
        | Detail::NotARegister {
            name, is_of_bits, ..
        } => {
            let kind = if *is_of_bits {
                "classical bit"
            } else {
                "qubit"
            };
            format!("{kind} {name} is indexed by other than one number of its own")
        }
        Detail::UndeclaredBit { name, .. } => format!("classical bit {name} is not declared"),
        Detail::RegisterSizesDiffer { .. } => {
            "a gate on registers of different sizes is not supported".to_owned()
        }
        Detail::UndeclaredQubit { name } => format!("qubit {name} is not declared"),
        Detail::MeasurementSize { qubits, bits } => {
            format!("a measurement of {qubits} qubits into {bits} classical bits is not supported")
        }
        Detail::RegisterSize { written, .. } => {
            format!("a register's size must be a whole number, not {written}")
        }
        Detail::MissingInclude { file } => {
            format!("the file {file} is included, but was not sent with the circuit")
        }
        Detail::MissingInput { .. } => "inputs and outputs are not supported".to_owned(),
        Detail::UnknownGrammar { name } => {
            format!("calibration grammar {name} is not supported")
        }
        Detail::UnknownExtern { name } => format!("extern {name} is not supported"),
        Detail::UnknownFrame { name } => {
            format!("{name} is not a frame the device publishes: they are named {FRAME_NAMES}")
        }
        Detail::FrameDeclaration { .. } => "frames other than the device's are not supported: \
             play on q12_drive, q12_readout or q12_q13_coupler"
            .to_owned(),
        Detail::UnknownWaveform { name } => format!("waveform {name} is not supported"),
        Detail::EmptyWaveform {} => "a waveform of no samples is not supported".to_owned(),
        Detail::ArgumentCount {
            function, takes, ..
        } => get_argument_count_refusal(function, takes),
        Detail::UnknownFunction { name } => {
            format!("{name} in a pulse-level block is not supported")
        }
        Detail::DiscardedCapture { function } if function == "capture_v1" => format!(
            "a capture_v1 that keeps no result is not supported: assign it to a classical \
             bit, as c[0] = {CAPTURE_USAGE}"
        ),
        Detail::DiscardedCapture { function } => {
            format!("{function} in a pulse-level block is not supported")
        }
        Detail::UnsupportedCapture { .. } | Detail::NotACapture { .. } => NOT_CAPTURE_V1.to_owned(),
        _ => return None,
    })
}

/// The reason qrace-control gives, where it has no wording of the device's
pub(crate) fn get_generic_refusal(error: &Error) -> String {
    format!("qrace-control refuses the circuit: {}", error.message)
}

/// A gate given other numbers of parameters or qubits than it takes, each as
/// `[parameters, qubits]`
fn get_arity_refusal(gate: &str, takes: [u64; 2], given: [u64; 2]) -> String {
    let [takes_arguments, takes_qubits] = takes;
    let [given_arguments, given_qubits] = given;
    let mut wrong = Vec::new();
    if given_arguments != takes_arguments {
        wrong.push(format_count(given_arguments, "parameter"));
    }
    if given_qubits != takes_qubits {
        wrong.push(format_count(given_qubits, "qubit"));
    }
    format!(
        "gate {gate} takes {} and {}, but got {}",
        format_count(takes_arguments, "parameter"),
        format_count(takes_qubits, "qubit"),
        wrong.join(" and ")
    )
}

/// The count of the noun in words, as 1 qubit or 2 qubits
fn format_count(count: u64, noun: &str) -> String {
    if count == 1 {
        format!("{count} {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// Why a value cannot be computed, in the words of Python's errors
fn describe_value_fault(fault: ValueFault) -> Option<&'static str> {
    match fault {
        ValueFault::DivisionByZero => Some("division by zero"),
        ValueFault::Overflow => Some("overflow"),
        ValueFault::NotFinite => Some("math domain error"),
        _ => None,
    }
}

/// The node of OpenPulse's syntax tree each way of writing a value is
fn get_node_type(found: &str) -> &str {
    match found {
        "name" => "Identifier",
        "integer" => "IntegerLiteral",
        "float" => "FloatLiteral",
        "imaginary" => "ImaginaryLiteral",
        "duration" => "DurationLiteral",
        "boolean" => "BooleanLiteral",
        "bitstring" => "BitstringLiteral",
        "unary" => "UnaryExpression",
        "binary" => "BinaryExpression",
        "index" => "IndexExpression",
        "cast" => "Cast",
        "concatenation" => "Concatenation",
        "durationof" => "DurationOf",
        "sizeof" => "SizeOf",
        other => other,
    }
}

/// The wording of a call given other than the arguments its function takes
fn get_argument_count_refusal(function: &str, takes: &[u64]) -> String {
    match function {
        "capture_v1" => {
            format!("capture_v1 takes a readout frame and a duration, as {CAPTURE_USAGE}")
        }
        name if FRAME_INSTRUCTIONS.contains(&name) => {
            format!("{name} takes a frame and one argument")
        }
        name => {
            let counts: Vec<String> = takes.iter().map(ToString::to_string).collect();
            format!("waveform {name} takes {} arguments", counts.join(" or "))
        }
    }
}
