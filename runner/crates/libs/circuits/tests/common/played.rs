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

//! What qrace-control plays of statements on a device configuration

#![allow(dead_code)]

use qrace_backend_circuits::RELAXATION_DURATION;
use qrace_control::qasm;
use qrace_control::schedule::{
    self, ConversionOptions, LoopStrategy, PulseOperation, QuantumDevice, TimedOperation,
};

/// The operations of the program, timed on the device
pub fn timed(program: &str, device: &QuantumDevice) -> Vec<TimedOperation> {
    let program = qasm::parse(program).expect("a program");
    let mut options = ConversionOptions::default();
    options.time_step = Some(1e-9);
    options.device = Some(device.clone());
    options.loop_strategy = Some(LoopStrategy::Unrolled);
    let converted = schedule::convert_to_schedule_with(&program, &options).expect("a schedule");
    schedule::compile_to_device(&converted, device)
        .expect("a timed schedule")
        .operations
}

/// The name of the kind of operation
pub fn name(operation: &PulseOperation) -> &'static str {
    match operation {
        PulseOperation::IdlePulse { .. } => "IdlePulse",
        PulseOperation::SquarePulse { .. } => "SquarePulse",
        PulseOperation::NumericalPulse { .. } => "NumericalPulse",
        PulseOperation::ShiftClockPhase { .. } => "ShiftClockPhase",
        PulseOperation::SetClockPhase { .. } => "SetClockPhase",
        PulseOperation::SetClockFrequency { .. } => "SetClockFrequency",
        PulseOperation::IqIntegration { .. } => "IQIntegration",
        other => panic!("{other:?}"),
    }
}

/// An operation of a compiled shot, its times in ns from the end of the relaxation
#[derive(Debug, Clone)]
pub struct Played {
    pub name: &'static str,
    pub port: Option<String>,
    pub clock: Option<String>,
    pub time: i64,
    pub duration: i64,
    pub operation: PulseOperation,
}

/// What is played of the program but its idles and, unless asked for, its phase shifts and
/// frequencies
pub fn played(program: &str, device: &QuantumDevice, shifts: bool) -> Vec<Played> {
    timed(program, device)
        .into_iter()
        .map(|timed| {
            let operation = timed.operation;
            Played {
                name: name(&operation),
                port: schedule::get_port(&operation).map(Into::into),
                clock: schedule::get_clock(&operation).map(Into::into),
                time: ((timed.time - RELAXATION_DURATION) * 1e9).round_ties_even() as i64,
                duration: (schedule::get_duration(&operation) * 1e9).round_ties_even() as i64,
                operation,
            }
        })
        .filter(|played| {
            played.name != "IdlePulse"
                && (shifts
                    || !["ShiftClockPhase", "SetClockPhase", "SetClockFrequency"]
                        .contains(&played.name))
        })
        .collect()
}
