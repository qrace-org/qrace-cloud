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

//! Reads a job's circuit with qrace-control before it is compiled: whether the device takes it, where
//! its acquisitions go and what its cal blocks and defcals do on the device's frames
//!
//! The circuit is converted and timed as it was written, on a device configuration of the
//! device's qubits and couplers with a stand-in for every calibrated pulse, so that what is
//! refused here does not change with the calibration.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use qrace_control::qasm::ast::StatementKind;
use qrace_control::schedule::{
    self, Complex64, ConversionOptions, LoopStrategy, ProgramSummary, PulseOperation as Op,
    QuantumDevice, RegisterSummary, Schedule,
};
use qrace_control::{Detail, ErrorKind, Position, qasm};
use serde::{Deserialize, Serialize};

use crate::libs::circuits::circuit::{
    CircuitJobParams, CircuitReadout, Measurement, QasmCircuit, RAW_MEAS_LEVEL,
};
use crate::libs::circuits::configuration::get_reading_config;
use crate::libs::circuits::device::parse_qubit_name;
use crate::libs::circuits::frame::Frame;
use crate::libs::circuits::limits::get_calibrated_frame_frequencies;
use crate::libs::circuits::pulses::{PulseOperation, PulseUse};
use crate::libs::circuits::refusal::{
    CircuitError, NOT_A_NUMBER, NOT_CAPTURE_V1, Refusal, get_generic_refusal, get_refusal,
};
use crate::libs::circuits::waveforms::python_sum;
use crate::libs::config;
use crate::libs::config::device_parameters::RunnerConfig;

/// The most operations a circuit may write out, its loops and subroutines counted each time they
/// are run: a Q1 sequencer holds 16384 instructions, and 100000 operations take a few hundred MB
/// to compile
pub const MAX_OPERATIONS: u64 = 100_000;
/// the most traces of a job: each takes a run of its circuit, compiled for it alone
const MAX_TRACES: usize = 256;
const UNKEPT_MEASUREMENT: &str = "a measurement that keeps no result is not supported";

/// The line a calibrated pulse is needed on
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NeedKind {
    Drive,
    Read,
    Coupler,
}

/// A calibrated pulse that a circuit's gates need
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GateNeed {
    pub kind: NeedKind,
    /// the numbers in the ids of the qubit, or of the coupler's two
    pub qubit_ids: Vec<i64>,
}

/// A circuit as read for a device
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReadCircuit {
    pub readout: CircuitReadout,
    /// the label of each acquisition channel's results, in the channels' order
    pub labels: Vec<String>,
    /// what its cal blocks and defcals do on the frames; none if it has neither
    pub pulses: Option<PulseUse>,
    /// the calibrated pulses its gates need, in the order they first need them
    pub needs: Vec<GateNeed>,
    /// the published frames it uses, in the order it first uses them
    pub frames: Vec<String>,
    /// why it cannot run although it was read, for the device's limits to refuse in their words
    /// first; none if it can
    pub refusal: Option<String>,
    /// how many operations it was read as, its loops written out
    #[serde(skip)]
    pub num_operations: u64,
}

/// Refuses a job of more traces than it may record
pub(crate) fn check_trace_count(
    circuits: &[ReadCircuit],
    params: &CircuitJobParams,
) -> Result<(), CircuitError> {
    let count: usize = circuits.iter().map(|circuit| circuit.labels.len()).sum();
    if params.meas_level == RAW_MEAS_LEVEL && count > MAX_TRACES {
        return Err(CircuitError::unsupported(format!(
            "a job of meas_level 0 measures at most {MAX_TRACES} times a shot, not {count}"
        )));
    }
    Ok(())
}

impl ReadCircuit {
    /// Its pulses, and the times that the job plays them: a trace is recorded in a run of its own
    pub(crate) fn get_played_pulses(&self, params: &CircuitJobParams) -> (Option<&PulseUse>, u64) {
        let runs = if params.meas_level == RAW_MEAS_LEVEL {
            self.labels.len() as u64
        } else {
            1
        };
        (self.pulses.as_ref(), params.shots.saturating_mul(runs))
    }
}

/// What a circuit is read with: what of a device's runner config its reading depends on
#[derive(Debug, Clone)]
pub struct ReadingContext {
    qubit_ids: Vec<i64>,
    couplings: Vec<(i64, i64)>,
    calibrated: Result<IndexMap<String, f64>, String>,
    max_clbits: i64,
    dt: f64,
}

/// What qrace-control converted a circuit to, and the device configuration it converted it for
// `Arc`: the configuration is shared with the cache it comes from
type Converted = (Schedule, Arc<QuantumDevice>);

/// What a circuit's operations acquire, need of the calibration and do on the frames
// `'s`: the labels are borrowed from the schedule the operations are of
#[derive(Default)]
struct Uses<'s> {
    /// the qubit measured, by the label of its acquisition
    acquisitions: BTreeMap<&'s str, i64>,
    needs: IndexSet<GateNeed>,
    frames: IndexSet<String>,
    operations: Vec<PulseOperation>,
}

/// Reads a circuit of a gate-level job for the device, each circuit qubit i being the device's
/// i-th qubit; see [`ReadingContext::read`]
pub fn read_circuit(
    circuit: &QasmCircuit,
    config: &RunnerConfig,
) -> Result<ReadCircuit, CircuitError> {
    ReadingContext::new(config).read(circuit)
}

impl ReadingContext {
    /// What circuits are read with on the device of the config
    pub fn new(config: &RunnerConfig) -> Self {
        let device = &config.device_config;
        Self {
            qubit_ids: device.qubit_numbers(),
            couplings: device
                .qubit_ids_coupler_map()
                .into_iter()
                .map(|(pair, _)| pair)
                .collect(),
            calibrated: get_calibrated_frame_frequencies(config).map_err(|e| e.to_string()),
            max_clbits: config.general_config.max_clbits,
            dt: config.general_config.dt,
        }
    }

    /// Reads a circuit of a gate-level job for the device, each circuit qubit i being the
    /// device's i-th qubit
    ///
    /// What the device's calibration holds, as which qubits are calibrated, is not checked: it
    /// may change before the circuit runs. A circuit that moves a frame below 0 Hz has only that
    /// among its pulses, and a refusal.
    ///
    /// This needs the stack of a [`CircuitPool`](crate::libs::circuits::CircuitPool) thread.
    pub fn read(&self, circuit: &QasmCircuit) -> Result<ReadCircuit, CircuitError> {
        let summary = get_summary(circuit)?;
        // first, as the two of a name would count as qubits of their own
        check_register_names(circuit, &summary)?;
        self.check_qubit_count(circuit, &summary)?;
        let num_clbits = self.count_clbits(circuit, &summary)?;
        check_declarations(&summary)?;
        match self.convert(circuit, &summary)? {
            Ok(converted) => self.read_converted(circuit, num_clbits, &summary, converted),
            Err(error) => read_unconverted(circuit, num_clbits, &error, &summary),
        }
    }

    /// Checks the circuit has no more qubits than the device, counted without making its
    /// registers
    fn check_qubit_count(
        &self,
        circuit: &QasmCircuit,
        summary: &ProgramSummary,
    ) -> Result<(), CircuitError> {
        // a circuit may name the device's qubits, as $5, without declaring any
        let highest = match summary.highest_hardware_qubit {
            Some(highest) => u128::from(highest) + 1,
            None => 0,
        };
        let num_qubits = sum_global_sizes(&summary.qubit_registers).max(highest);
        let max_qubits = self.qubit_ids.len() as u128;
        if num_qubits > max_qubits {
            let name = &circuit.name;
            let message =
                format!("circuit {name} has {num_qubits} qubits, but the device has {max_qubits}");
            let position = self.find_excess_qubit(circuit, summary);
            return Err(CircuitError::Unsupported(Refusal::at(position, message)));
        }
        Ok(())
    }

    /// Where a circuit declares more qubits than the device has, or uses one that it has not
    fn find_excess_qubit(
        &self,
        circuit: &QasmCircuit,
        summary: &ProgramSummary,
    ) -> Option<Position> {
        let max_qubits = self.qubit_ids.len() as u128;
        if sum_global_sizes(&summary.qubit_registers) > max_qubits {
            return find_excess_register(circuit, summary, max_qubits);
        }
        let error = self.convert(circuit, summary).ok()?.err()?;
        match error.detail.as_deref() {
            Some(Detail::QubitNotOnDevice { .. }) => error.position,
            _ => None,
        }
    }

    /// The number of the circuit's classical bits, which must be within the device's
    fn count_clbits(
        &self,
        circuit: &QasmCircuit,
        summary: &ProgramSummary,
    ) -> Result<u64, CircuitError> {
        let num_clbits = sum_global_sizes(&summary.bit_registers);
        let max_clbits = self.max_clbits;
        if num_clbits > max_clbits.max(0) as u128 {
            let name = &circuit.name;
            return Err(CircuitError::unsupported(format!(
                "circuit {name} has {num_clbits} classical bits, but the device takes at most \
                 {max_clbits}"
            )));
        }
        Ok(num_clbits as u64)
    }

    /// Converts the circuit for the device's frames, with a stand-in for each that is not calibrated, for
    /// the device's limits to refuse. The inner error is qrace-control's.
    // two layers of `Result`: the outer is an error of this runner's, the inner qrace-control's
    fn convert(
        &self,
        circuit: &QasmCircuit,
        summary: &ProgramSummary,
    ) -> Result<Result<Converted, qrace_control::Error>, CircuitError> {
        let calibrated = self.get_calibrated()?;
        let mut frames = list_calibrated_frames(calibrated);
        frames.extend(list_placeholder_frames(summary, calibrated));
        Ok(self.convert_with_frames(circuit, &frames))
    }

    /// Converts the circuit for a device that has these frames
    fn convert_with_frames(
        &self,
        circuit: &QasmCircuit,
        frames: &[(String, String, f64)],
    ) -> Result<Converted, qrace_control::Error> {
        let device = get_reading_config(&self.qubit_ids, &self.couplings, frames)?;
        let schedule = self.convert_program(circuit, &device)?;
        Ok((schedule, device))
    }

    /// The frequency of each calibrated frame
    fn get_calibrated(&self) -> Result<&IndexMap<String, f64>, CircuitError> {
        let calibrated = self.calibrated.as_ref();
        calibrated.map_err(|message| CircuitError::Internal(message.clone()))
    }

    /// qrace-control's schedule of the circuit, its loops written out
    fn convert_program(
        &self,
        circuit: &QasmCircuit,
        device: &QuantumDevice,
    ) -> Result<Schedule, qrace_control::Error> {
        let program = qasm::parse(&circuit.qasm)?;
        let mut options = ConversionOptions::default();
        options.includes.clone_from(&circuit.includes);
        options.time_step = Some(self.dt);
        options.loop_strategy = Some(LoopStrategy::Unrolled);
        options.device = Some(device.clone());
        options.should_check_edges = true;
        options.max_operations = Some(MAX_OPERATIONS);
        schedule::convert_to_schedule_with(&program, &options)
    }

    /// Reads a converted circuit: its measurements, its pulses and what it needs
    fn read_converted(
        &self,
        circuit: &QasmCircuit,
        num_clbits: u64,
        summary: &ProgramSummary,
        (schedule, device_config): Converted,
    ) -> Result<ReadCircuit, CircuitError> {
        let bits = index_bits(summary);
        let acquired = find_acquired_bits(&schedule, &bits)?;
        check_assignments(&schedule.assigned_bits, summary)?;
        check_num_clbits(circuit, num_clbits)?;
        let timed = schedule::compile_to_device(&schedule, &device_config)
            .map_err(|error| to_circuit_error(&error, summary))?;

        let mut uses = Uses::default();
        let mut num_operations = 0;
        for timed_operation in timed.get_leaf_operations() {
            num_operations += 1;
            uses.add(&timed_operation.operation, self.dt)?;
        }
        let calibrated = self.get_calibrated()?;
        for frame in schedule
            .calibration_blocks
            .iter()
            .flat_map(|block| &block.frames)
        {
            if !calibrated.contains_key(frame) {
                uses.add_missing_frame(frame);
            }
        }

        let measurements = list_measurements(&acquired, &uses.acquisitions, &bits)?;
        let blocks = &schedule.calibration_blocks;
        let pulses = if blocks.is_empty() {
            None
        } else {
            Some(PulseUse {
                operations: uses.operations,
                duration: python_sum(blocks.iter().map(|block| block.duration)),
            })
        };
        Ok(ReadCircuit {
            readout: CircuitReadout {
                name: circuit.name.clone(),
                num_clbits,
                measurements,
            },
            labels: acquired.keys().map(|label| (*label).to_owned()).collect(),
            pulses,
            needs: uses.needs.into_iter().collect(),
            frames: uses.frames.into_iter().collect(),
            refusal: None,
            num_operations,
        })
    }
}

impl<'s> Uses<'s> {
    /// Adds what one operation does; `dt` is the time between a waveform's samples
    fn add(&mut self, op: &'s Op, dt: f64) -> Result<(), CircuitError> {
        match op {
            Op::ShiftClockPhase { clock, .. } => self.add_phase_shift(clock)?,
            Op::SetClockFrequency { clock, frequency } => {
                self.add_frequency_setting(clock, *frequency);
            }
            Op::SquarePulse { port, .. } | Op::NumericalPulse { port, .. } => {
                self.add_pulse(op, port, dt)?;
            }
            Op::IqIntegration {
                port, acq_label, ..
            }
            | Op::ThresholdedIqIntegration {
                port, acq_label, ..
            }
            | Op::Trace {
                port, acq_label, ..
            } => self.add_acquisition(op, port, acq_label)?,
            _ => {}
        }
        Ok(())
    }

    /// Records a frame that is only delayed or barred, which leaves no operation to show it
    fn add_missing_frame(&mut self, missing: &str) {
        if self.frames.insert(missing.to_owned()) {
            self.operations.push(PulseOperation::FrameUse {
                frame: missing.to_owned(),
            });
        }
    }

    /// A shift of the phase of a frame, or that a gate makes on a qubit's drive
    fn add_phase_shift(&mut self, clock: &str) -> Result<(), CircuitError> {
        let (kind, name) = clock.split_once('.').unwrap_or((clock, ""));
        if kind == "frame" || kind == "placeholder" {
            self.frames.insert(name.to_owned());
            self.operations.push(PulseOperation::FrameUse {
                frame: name.to_owned(),
            });
        } else {
            // a gate's phase shift, on the clock of a qubit's drive
            self.needs.insert(GateNeed {
                kind: NeedKind::Drive,
                qubit_ids: vec![parse_qubit_id(kind)?],
            });
        }
        Ok(())
    }

    /// A setting of the frequency of a frame's clock
    fn add_frequency_setting(&mut self, clock: &str, frequency: Option<f64>) {
        let name = match clock.split_once('.') {
            Some((_, name)) => name,
            None => "",
        };
        self.frames.insert(name.to_owned());
        if let Some(frequency) = frequency {
            self.operations.push(PulseOperation::FrequencySetting {
                frame: name.to_owned(),
                frequency,
            });
        }
    }

    /// A gate's pulse, or one played on a frame
    fn add_pulse(&mut self, op: &Op, port: &str, dt: f64) -> Result<(), CircuitError> {
        let (kind, name, line) = split_port(port);
        if kind == "gate" {
            self.needs.insert(get_gate_need(name, line)?);
        } else {
            self.frames.insert(name.to_owned());
            let duration = schedule::get_duration(op);
            self.operations.push(get_play(name, op, duration, dt)?);
        }
        Ok(())
    }

    /// An acquisition of a gate's measurement, or a capture on a frame
    fn add_acquisition(
        &mut self,
        op: &Op,
        port: &str,
        acq_label: &'s str,
    ) -> Result<(), CircuitError> {
        let (kind, name, line) = split_port(port);
        if kind == "gate" {
            self.needs.insert(get_gate_need(name, line)?);
            self.acquisitions.insert(acq_label, parse_qubit_id(name)?);
        } else {
            self.frames.insert(name.to_owned());
            let qubit = check_capture(name, op)?;
            self.operations.push(PulseOperation::Capture {
                frame: name.to_owned(),
                duration: schedule::get_duration(op),
            });
            self.acquisitions.insert(acq_label, qubit);
        }
        Ok(())
    }
}

/// What the circuit declares
fn get_summary(circuit: &QasmCircuit) -> Result<ProgramSummary, CircuitError> {
    schedule::inspect_program(&circuit.qasm, &circuit.includes).map_err(|error| {
        if is_in_included_file(&error) {
            return CircuitError::unsupported_at(&error, &error.message);
        }
        match error.detail.as_deref() {
            Some(
                detail @ (Detail::MissingInclude { .. }
                | Detail::RegisterSize { .. }
                | Detail::Computation { .. }),
            ) => {
                let message = get_refusal(detail).unwrap_or_else(|| get_generic_refusal(&error));
                CircuitError::unsupported_at(&error, message)
            }
            // what is evaluated here is a register's size
            Some(Detail::UnknownValue { .. }) => CircuitError::unsupported_at(&error, NOT_A_NUMBER),
            _ if error.kind == ErrorKind::Unsupported => {
                CircuitError::unsupported_at(&error, get_generic_refusal(&error))
            }
            _ => refuse_invalid_qasm(circuit, &error),
        }
    })
}

/// The circuit's text is not OpenQASM 3, at the place given where it is known
fn refuse_invalid_qasm(circuit: &QasmCircuit, error: &qrace_control::Error) -> CircuitError {
    let prefix = format!("circuit {} is not valid OpenQASM 3", circuit.name);
    let reason = &error.message;
    let mut refusal = Refusal::at(error.position, format!("{prefix}: {reason}"));
    if let (Some(line), Some(column)) = (refusal.line, refusal.column) {
        refusal.message = format!("{prefix}: line {line}, column {column}: {reason}");
    }
    CircuitError::Unsupported(refusal)
}

/// The qubits or bits of the registers declared outside subroutines
fn sum_global_sizes(registers: &[schedule::RegisterSummary]) -> u128 {
    registers
        .iter()
        .filter(|register| register.is_global)
        .map(|register| u128::from(register.size))
        .sum()
}

/// Refuses a register of qubits or bits under a name that another has
fn check_register_names(
    circuit: &QasmCircuit,
    summary: &ProgramSummary,
) -> Result<(), CircuitError> {
    let registers = summary.qubit_registers.iter().chain(&summary.bit_registers);
    let mut names = BTreeSet::new();
    let repeated = registers
        .filter(|register| register.is_global)
        .find(|register| !names.insert(&register.name));
    match repeated {
        None => Ok(()),
        Some(RegisterSummary { name, .. }) => Err(CircuitError::Unsupported(Refusal::at(
            find_second_declaration(circuit, name),
            format!("'{name}' is declared already"),
        ))),
    }
}

/// Where a name is declared for the second time, if that is in the circuit itself
fn find_second_declaration(circuit: &QasmCircuit, name: &str) -> Option<Position> {
    let program = qasm::parse(&circuit.qasm).ok()?;
    let names = program
        .statements
        .iter()
        .filter_map(|statement| match &statement.kind {
            StatementKind::QubitDeclaration { qubit, .. } => Some(qubit),
            StatementKind::ClassicalDeclaration { identifier, .. }
            | StatementKind::IODeclaration { identifier, .. } => Some(identifier),
            _ => None,
        });
    let second = names.filter(|identifier| identifier.name == name).nth(1)?;
    Some(Position {
        line: second.span.start_line,
        column: second.span.start_column + 1,
    })
}

/// Where the register is declared with which a circuit has more than `max` qubits
fn find_excess_register(
    circuit: &QasmCircuit,
    summary: &ProgramSummary,
    max: u128,
) -> Option<Position> {
    // the registers of an included file are not among the declarations here
    if !circuit.includes.is_empty() {
        return None;
    }
    let program = qasm::parse(&circuit.qasm).ok()?;
    let declarations = program
        .statements
        .iter()
        .filter(|statement| matches!(statement.kind, StatementKind::QubitDeclaration { .. }));
    let mut count = 0;
    for (declaration, register) in declarations.zip(&summary.qubit_registers) {
        count += u128::from(register.size);
        if count > max {
            return Some(Position {
                line: declaration.span.start_line,
                column: declaration.span.start_column + 1,
            });
        }
    }
    None
}

/// Refuses the defcals and externs the device takes none of
fn check_declarations(summary: &ProgramSummary) -> Result<(), CircuitError> {
    for calibration in &summary.calibrations {
        if !calibration
            .qubits
            .iter()
            .all(|qubit| qubit.starts_with('$'))
        {
            return Err(CircuitError::unsupported(
                "a defcal of other than physical qubits, as $0, is not supported",
            ));
        }
        if calibration.has_result || calibration.name == "measure" {
            return Err(CircuitError::unsupported(
                "a defcal with a result, as of measure, is not supported",
            ));
        }
        if calibration.name == "reset" {
            return Err(CircuitError::unsupported(
                "a defcal of reset is not supported",
            ));
        }
    }
    for external in &summary.externs {
        if ["capture_v0", "capture_v2", "capture_v3"].contains(&external.name.as_str()) {
            return Err(CircuitError::unsupported(format!(
                "extern {} is not supported",
                external.name
            )));
        }
    }
    Ok(())
}

/// Each calibrated frame, as its name, its port and its frequency
fn list_calibrated_frames(calibrated: &IndexMap<String, f64>) -> Vec<(String, String, f64)> {
    calibrated
        .iter()
        .map(|(name, frequency)| (name.clone(), format!("frame:{name}"), *frequency))
        .collect()
}

/// The name qrace-control takes for no frame of the device, if that is why it refuses the circuit: a
/// delay or barrier of such a name it takes for one of a qubit
fn find_unknown_frame(error: &qrace_control::Error, summary: &ProgramSummary) -> Option<String> {
    match error.detail.as_deref()? {
        Detail::UnknownFrame { name } => Some(name.clone()),
        Detail::UndeclaredQubit { name } if summary.frames.contains(name) => Some(name.clone()),
        _ => None,
    }
}

/// A stand-in for each frame the circuit names that the device has and has not calibrated
fn list_placeholder_frames(
    summary: &ProgramSummary,
    calibrated: &IndexMap<String, f64>,
) -> Vec<(String, String, f64)> {
    summary
        .frames
        .iter()
        .filter(|name| !calibrated.contains_key(*name) && Frame::is_canonical(name))
        .map(|name| (name.clone(), format!("placeholder:{name}"), 1e9))
        .collect()
}

/// What to make of a circuit that qrace-control does not convert: a refusal, unless it moves a
/// frame below 0 Hz, which the device's limits are to refuse
fn read_unconverted(
    circuit: &QasmCircuit,
    num_clbits: u64,
    error: &qrace_control::Error,
    summary: &ProgramSummary,
) -> Result<ReadCircuit, CircuitError> {
    if let Some(Detail::NegativeFrequency { frame, hertz }) = error.detail.as_deref() {
        check_num_clbits(circuit, num_clbits)?;
        return Ok(get_refused_setting(
            circuit,
            num_clbits,
            frame,
            *hertz,
            &error.message,
        ));
    }
    Err(to_circuit_error(error, summary))
}

/// Checks the number of bits a job declares for a circuit is that of its OpenQASM
fn check_num_clbits(circuit: &QasmCircuit, num_clbits: u64) -> Result<(), CircuitError> {
    match circuit.num_clbits {
        Some(declared) if declared != num_clbits => Err(CircuitError::unsupported(format!(
            "circuit {} declares {declared} classical bits, but its OpenQASM has {num_clbits}",
            circuit.name
        ))),
        _ => Ok(()),
    }
}

/// A circuit that moves a frame below 0 Hz, which qrace-control does not convert, as the setting of
/// the frame's frequency alone: the device's limits are on how far a frame moves, and say that it
/// is too far
fn get_refused_setting(
    circuit: &QasmCircuit,
    num_clbits: u64,
    frame: &str,
    hertz: f64,
    reason: &str,
) -> ReadCircuit {
    ReadCircuit {
        readout: CircuitReadout {
            name: circuit.name.clone(),
            num_clbits,
            measurements: Vec::new(),
        },
        labels: Vec::new(),
        pulses: Some(PulseUse {
            operations: vec![PulseOperation::FrequencySetting {
                frame: frame.to_owned(),
                frequency: hertz,
            }],
            duration: 0.0,
        }),
        needs: Vec::new(),
        frames: vec![frame.to_owned()],
        refusal: Some(format!("qrace-control refuses the circuit: {reason}")),
        num_operations: MAX_OPERATIONS,
    }
}

/// A circuit that qrace-control refuses, in the runner's words where the device's users have been
/// told the reason in them
fn to_circuit_error(error: &qrace_control::Error, summary: &ProgramSummary) -> CircuitError {
    if is_in_included_file(error) {
        return CircuitError::unsupported_at(error, &error.message);
    }
    let message = match find_unknown_frame(error, summary) {
        Some(name) => get_refusal(&Detail::UnknownFrame { name }),
        None => match error.detail.as_deref() {
            Some(detail) => get_refusal(detail),
            None => None,
        },
    };
    let message = message.unwrap_or_else(|| get_generic_refusal(error));
    CircuitError::unsupported_at(error, message)
}

/// Whether what is wrong is in a file the circuit includes, which qrace-control's message then begins
/// with, as `in 'gates.qasm', line 3, column 1: …`, while the error's place is that of the include
fn is_in_included_file(error: &qrace_control::Error) -> bool {
    error.message.starts_with("in '")
}

/// The index of each classical bit of the program's global registers, by the names qrace-control
/// gives it, as c or c[1]; a name a local register shares is left out
fn index_bits(summary: &ProgramSummary) -> BTreeMap<String, u64> {
    let local: BTreeSet<&str> = summary
        .bit_registers
        .iter()
        .filter(|register| !register.is_global)
        .map(|register| register.name.as_str())
        .collect();
    let mut indices = BTreeMap::new();
    let mut first = 0;
    for register in summary.bit_registers.iter().filter(|r| r.is_global) {
        if !local.contains(register.name.as_str()) {
            if register.size == 1 {
                indices.insert(register.name.clone(), first);
            }
            for index in 0..register.size {
                indices.insert(format!("{}[{index}]", register.name), first + index);
            }
        }
        first += register.size;
    }
    indices
}

/// The classical bit, if any, of each acquisition's label, in the labels' order; refused if a
/// measurement keeps no result
// `'s`: the labels and bits are borrowed from the schedule
fn find_acquired_bits<'s>(
    schedule: &'s Schedule,
    bits: &BTreeMap<String, u64>,
) -> Result<IndexMap<&'s str, Option<&'s str>>, CircuitError> {
    // a label of a later acquisition takes the place of the earlier, where it was first
    let mut acquired = IndexMap::new();
    for acquisition in &schedule.acquisitions {
        acquired.insert(acquisition.label.as_str(), acquisition.bit.as_deref());
    }
    for bit in acquired.values() {
        let is_kept = matches!(bit, Some(bit) if bits.contains_key(*bit));
        if !is_kept {
            return Err(CircuitError::unsupported(UNKEPT_MEASUREMENT));
        }
    }
    Ok(acquired)
}

/// Refuses an assignment to a classical bit of other than what is measured into it, which
/// qrace-control leaves out of the results
fn check_assignments(assigned: &[String], summary: &ProgramSummary) -> Result<(), CircuitError> {
    let names: BTreeSet<&str> = summary
        .bit_registers
        .iter()
        .filter(|register| register.is_global)
        .map(|register| register.name.as_str())
        .collect();
    if assigned
        .iter()
        .any(|bit| names.contains(bit.split('[').next().unwrap_or(bit)))
    {
        return Err(CircuitError::unsupported(
            "an assignment to a classical bit is not supported: a job's results are what is \
             measured into its bits",
        ));
    }
    Ok(())
}

/// The number in the qubit's element name, e.g. 6 of q06
fn parse_qubit_id(element: &str) -> Result<i64, CircuitError> {
    parse_qubit_name(element).ok_or_else(|| {
        CircuitError::Internal(format!(
            "invalid literal for int() with base 10: '{}'",
            element.trim_start_matches('q')
        ))
    })
}

/// The kind, name and line of a port `kind:name:line`
fn split_port(port: &str) -> (&str, &str, &str) {
    let mut parts = port.split(':');
    let kind = parts.next().unwrap_or_default();
    let name = parts.next().unwrap_or_default();
    (kind, name, parts.next().unwrap_or_default())
}

/// The calibrated pulse a gate's pulse on the element's line needs
fn get_gate_need(name: &str, line: &str) -> Result<GateNeed, CircuitError> {
    if line == "fl" {
        let qubit_ids = name
            .split('_')
            .map(parse_qubit_id)
            .collect::<Result<_, _>>()?;
        return Ok(GateNeed {
            kind: NeedKind::Coupler,
            qubit_ids,
        });
    }
    Ok(GateNeed {
        kind: if line == "mw" {
            NeedKind::Drive
        } else {
            NeedKind::Read
        },
        qubit_ids: vec![parse_qubit_id(name)?],
    })
}

/// The play of a pulse on a frame
fn get_play(
    name: &str,
    pulse: &Op,
    duration: f64,
    dt: f64,
) -> Result<PulseOperation, CircuitError> {
    let (num_samples, peak, total) = match pulse {
        Op::SquarePulse { amplitude, .. } => {
            let samples = (duration / dt).round_ties_even();
            let peak = amplitude.re.hypot(amplitude.im);
            (samples.max(0.0) as u64, peak, samples * (peak * peak))
        }
        Op::NumericalPulse {
            samples, amplitude, ..
        } => measure_samples(samples, *amplitude)?,
        _ => return Err(CircuitError::Internal("not a pulse".to_owned())),
    };
    if peak > 1.0 + 1e-9 {
        return Err(CircuitError::unsupported(
            "a waveform has samples of a magnitude beyond 1",
        ));
    }
    Ok(PulseOperation::Play {
        frame: name.to_owned(),
        num_samples,
        peak,
        energy: total * dt,
    })
}

/// How many samples a sampled pulse plays, their largest magnitude and the sum of the squares
/// of their magnitudes
fn measure_samples(
    samples: &[Complex64],
    amplitude: Complex64,
) -> Result<(u64, f64, f64), CircuitError> {
    // its last sample is there for the last one's time to end at
    let kept = samples.len().saturating_sub(1);
    let magnitudes: Vec<f64> = samples[..kept]
        .iter()
        .map(|sample| get_magnitude(sample * amplitude))
        .collect();
    if magnitudes.is_empty() {
        return Err(CircuitError::Internal(
            "zero-size array to reduction operation maximum which has no identity".to_owned(),
        ));
    }
    let squares: Vec<f64> = magnitudes.iter().map(|x| x * x).collect();
    Ok((kept as u64, find_peak(&magnitudes), pairwise_sum(&squares)))
}

/// numpy's absolute value of a complex number, which the energies and peaks are got with; it
/// differs from `hypot` in the last bit of many
fn get_magnitude(value: Complex64) -> f64 {
    let (re, im) = (value.re.abs(), value.im.abs());
    let (larger, smaller) = (re.max(im), re.min(im));
    if larger == 0.0 || !larger.is_finite() {
        return value.re.hypot(value.im);
    }
    let ratio = smaller / larger;
    ratio.mul_add(ratio, 1.0).sqrt() * larger
}

/// The largest of the magnitudes, as numpy's maximum: one that is not a number makes the whole
/// peak one
fn find_peak(magnitudes: &[f64]) -> f64 {
    let mut peak = f64::NEG_INFINITY;
    for &x in magnitudes {
        if x > peak || x.is_nan() {
            peak = x;
        }
    }
    peak
}

/// numpy's sum of floats, which adds in pairs
// the order of the additions decides the result's last bits: keep it as it is
fn pairwise_sum(values: &[f64]) -> f64 {
    let count = values.len();
    if count < 8 {
        return values.iter().fold(0.0, |total, value| total + value);
    }
    if count <= 128 {
        return sum_block(values);
    }
    let half = count / 2;
    let half = half - half % 8;
    pairwise_sum(&values[..half]) + pairwise_sum(&values[half..])
}

/// The sum of a block of at least eight floats, by eight partial sums
fn sum_block(values: &[f64]) -> f64 {
    let count = values.len();
    let mut parts = [0.0; 8];
    parts.copy_from_slice(&values[..8]);
    let mut index = 8;
    while index < count - count % 8 {
        for (part, value) in parts.iter_mut().zip(&values[index..index + 8]) {
            *part += value;
        }
        index += 8;
    }
    let total = ((parts[0] + parts[1]) + (parts[2] + parts[3]))
        + ((parts[4] + parts[5]) + (parts[6] + parts[7]));
    values[index..]
        .iter()
        .fold(total, |total, value| total + value)
}

/// Refuses a capture on a frame that is not capture_v1's of a readout frame, and gets the
/// frame's qubit
fn check_capture(name: &str, capture: &Op) -> Result<i64, CircuitError> {
    if !matches!(capture, Op::IqIntegration { .. }) {
        return Err(CircuitError::unsupported(NOT_CAPTURE_V1));
    }
    let frame = Frame::from_name(name)
        .ok_or_else(|| CircuitError::Internal(format!("{name} is not a frame's name")))?;
    if frame.kind != config::device_parameters::FrameKind::Readout {
        return Err(CircuitError::unsupported(
            "capture_v1 takes a readout frame and a duration, as capture_v1(q12_readout, 2us)",
        ));
    }
    Ok(frame.qubit_ids[0])
}

/// Each acquisition's qubit and classical bit, in the labels' order
fn list_measurements(
    acquired: &IndexMap<&str, Option<&str>>,
    qubits: &BTreeMap<&str, i64>,
    bits: &BTreeMap<String, u64>,
) -> Result<Vec<Measurement>, CircuitError> {
    let mut measurements = Vec::new();
    for (label, bit) in acquired {
        let unknown = || CircuitError::Internal(format!("'{label}'"));
        let qubit_id = *qubits.get(label).ok_or_else(unknown)?;
        let found = match bit {
            Some(bit) => bits.get(*bit),
            None => None,
        };
        let clbit = *found.ok_or_else(unknown)?;
        measurements.push(Measurement { qubit_id, clbit });
    }
    Ok(measurements)
}
