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

//! Each circuit of a job, as it was written, compiled by qrace-control for the device's Qblox
//! clusters

use std::collections::BTreeMap;
use std::sync::Arc;

use indexmap::IndexMap;
use qrace_control::qasm;
use qrace_control::qblox::{self, ClusterInstructions, HardwareConfig};
use qrace_control::schedule::{
    self, ConversionOptions, LoopStrategy, QuantumDevice, TimedSchedule,
};
use serde_json::Value;

use crate::libs::circuits::circuit::{
    CircuitExperiment, CircuitJobParams, QasmCircuit, RAW_MEAS_LEVEL, get_experiment_name,
};
use crate::libs::circuits::configuration::{BuildError, get_device_config};
use crate::libs::circuits::defcals::add_pulse_calibration;
use crate::libs::circuits::device::{
    Device, DeviceError, get_device, get_element_name, get_frame_frequencies,
};
use crate::libs::circuits::limits::{check_pulse_limits, get_calibrated_frame_frequencies};
use crate::libs::circuits::pulses::PulseOperation;
use crate::libs::circuits::reading::{
    GateNeed, MAX_OPERATIONS, NeedKind, ReadCircuit, ReadingContext, check_trace_count,
};
use crate::libs::circuits::refusal::CircuitError;
use crate::libs::circuits::waveforms::python_sum;
use crate::libs::config;
use crate::libs::config::device_parameters::{DeviceCalibration, RunnerConfig};

/// A circuit's program, compiled for the clusters
#[derive(Debug, Clone)]
pub struct CompiledProgram {
    /// the circuit as it was written
    pub qasm: String,
    /// the label of each acquisition channel's results, in the channels' order
    pub labels: Vec<String>,
    /// the seconds from the start of a shot, where the phase of each oscillator is zero, to
    /// each channel's acquisition
    pub starts: Vec<f64>,
    /// each cluster's instructions, by its name, for each time the circuit is run: once, or
    /// once for each trace it records
    pub runs: Vec<BTreeMap<String, ClusterInstructions>>,
    /// the seconds one shot takes, its relaxation and trailing grid interval included
    pub shot_duration: f64,
}

/// A job's compiled circuits and the seconds they would take
#[derive(Debug, Clone)]
pub struct Preprocessed {
    pub experiments: Vec<CircuitExperiment<CompiledProgram>>,
    pub duration: f64,
}

/// Why a device cannot be set up to compile for
#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    #[error(transparent)]
    Build(#[from] BuildError),
    #[error(transparent)]
    QraceControl(#[from] qrace_control::Error),
    #[error(transparent)]
    Device(#[from] DeviceError),
    #[error("{0}")]
    Config(String),
}

/// What a device's circuits are compiled with: its runner config and calibration, and its
/// clusters' hardware config. A new calibration needs a new one, see [`Compiler::recalibrated`]
#[derive(Debug, Clone)]
pub struct Compiler {
    // `Arc`: cloning a compiler, or recalibrating it, shares these rather than copying them
    config: Arc<RunnerConfig>,
    hardware_document: Arc<Value>,
    hardware: Arc<HardwareConfig>,
    reading: ReadingContext,
    device: Device,
    frame_frequencies: IndexMap<String, f64>,
    device_config: Arc<QuantumDevice>,
}

impl Compiler {
    /// `hardware_config` is the clusters' Qblox hardware compilation config, as
    /// `crate::libs::config::hardware::load_hardware_config` reads it
    pub fn new(config: Arc<RunnerConfig>, hardware_config: Value) -> Result<Self, SetupError> {
        let text = config::pyjson::to_dumps(&hardware_config)
            .map_err(|error| SetupError::Config(error.to_string()))?;
        let hardware = Arc::new(HardwareConfig::from_json(&text)?);
        Self::build(config, Arc::new(hardware_config), hardware)
    }

    /// The same device with the runner config of a new calibration
    pub fn recalibrated(&self, config: Arc<RunnerConfig>) -> Result<Self, SetupError> {
        Self::build(
            config,
            self.hardware_document.clone(),
            self.hardware.clone(),
        )
    }

    /// The runner config, with the calibration it compiles with
    pub fn runner_config(&self) -> &Arc<RunnerConfig> {
        &self.config
    }

    /// The hardware config as qrace-control reads it, for its executor and calibrator
    pub fn hardware(&self) -> &Arc<HardwareConfig> {
        &self.hardware
    }

    /// The hardware config's document
    pub fn hardware_document(&self) -> &Value {
        &self.hardware_document
    }

    /// The device's calibrated qubits and couplers
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// The device configuration circuits are compiled with
    pub fn device_config(&self) -> &Arc<QuantumDevice> {
        &self.device_config
    }

    /// Adds to the calibration the frames the device's pulse-level jobs may play on and its
    /// gates' defcals, where its runner config sets pulse limits
    pub fn add_pulse_calibration(
        &self,
        calibration: DeviceCalibration,
    ) -> Result<DeviceCalibration, DeviceError> {
        add_pulse_calibration(calibration, &self.config, Some(&self.hardware_document))
    }

    /// Checks a job's pulse-level blocks keep to the device's limits, compiles its circuits and
    /// gets the seconds they would take, as the job's preprocessing does
    ///
    /// This needs the stack of a [`CircuitPool`](crate::libs::circuits::CircuitPool) thread.
    pub fn preprocess(&self, params: &CircuitJobParams) -> Result<Preprocessed, CircuitError> {
        let reads = self.read_all(&params.circuits)?;
        // checked again here, where the job runs, whatever way its file came
        check_trace_count(&reads, params)?;
        self.check_job_limits(&reads, params)?;
        let experiments =
            self.compile_all(&params.circuits, reads, params.shots, params.meas_level)?;
        check_every_circuit_measures(&params.circuits, &experiments)?;
        let duration = python_sum(experiments.iter().map(|experiment| experiment.duration));
        Ok(Preprocessed {
            experiments,
            duration,
        })
    }

    /// Compiles the circuits of a job for the clusters, each circuit qubit i being the i-th
    /// qubit of the device by its number, as before the job runs
    ///
    /// `meas_level` is a job's: at 0 the readouts are recorded as traces.
    ///
    /// This needs the stack of a [`CircuitPool`](crate::libs::circuits::CircuitPool) thread.
    pub fn to_circuit_experiments(
        &self,
        circuits: &[QasmCircuit],
        shots: u64,
        meas_level: i64,
    ) -> Result<Vec<CircuitExperiment<CompiledProgram>>, CircuitError> {
        let mut experiments = Vec::with_capacity(circuits.len());
        for (index, circuit) in circuits.iter().enumerate() {
            let read = self.reading.read(circuit)?;
            experiments.push(self.compile_experiment(index, circuit, read, shots, meas_level)?);
        }
        Ok(experiments)
    }

    /// A compiler of the config and the clusters' hardware
    fn build(
        config: Arc<RunnerConfig>,
        hardware_document: Arc<Value>,
        hardware: Arc<HardwareConfig>,
    ) -> Result<Self, SetupError> {
        let device = get_device(&config)?;
        let frame_frequencies = get_frame_frequencies(&config)?;
        let device_config = Arc::new(get_device_config(&config, Some(&hardware_document))?);
        Ok(Self {
            reading: ReadingContext::new(&config),
            config,
            hardware_document,
            hardware,
            device,
            frame_frequencies,
            device_config,
        })
    }

    /// Reads each circuit for the device
    fn read_all(&self, circuits: &[QasmCircuit]) -> Result<Vec<ReadCircuit>, CircuitError> {
        circuits
            .iter()
            .map(|circuit| self.reading.read(circuit))
            .collect()
    }

    /// Refuses a job whose pulse-level blocks are beyond the device's limits
    fn check_job_limits(
        &self,
        reads: &[ReadCircuit],
        params: &CircuitJobParams,
    ) -> Result<(), CircuitError> {
        let frequencies = get_calibrated_frame_frequencies(&self.config)
            .map_err(|error| CircuitError::Internal(error.to_string()))?;
        check_pulse_limits(
            reads.iter().map(|read| read.get_played_pulses(params)),
            self.config.pulse_limits.as_ref(),
            &frequencies,
        )
    }

    /// Compiles the circuits already read
    fn compile_all(
        &self,
        circuits: &[QasmCircuit],
        reads: Vec<ReadCircuit>,
        shots: u64,
        meas_level: i64,
    ) -> Result<Vec<CircuitExperiment<CompiledProgram>>, CircuitError> {
        let mut experiments = Vec::with_capacity(circuits.len());
        for (index, (circuit, read)) in circuits.iter().zip(reads).enumerate() {
            experiments.push(self.compile_experiment(index, circuit, read, shots, meas_level)?);
        }
        Ok(experiments)
    }

    /// Compiles the job's circuit at the index, if the calibration can run it
    fn compile_experiment(
        &self,
        index: usize,
        circuit: &QasmCircuit,
        read: ReadCircuit,
        shots: u64,
        meas_level: i64,
    ) -> Result<CircuitExperiment<CompiledProgram>, CircuitError> {
        if let Some(refusal) = &read.refusal {
            return Err(CircuitError::unsupported(refusal.clone()));
        }
        self.check_calibration(&read)?;
        self.check_sample_time(&read)?;
        let compiled = self.compile_program(circuit, read.labels, shots, meas_level)?;
        Ok(CircuitExperiment {
            name: get_experiment_name(&circuit.name, index + 1),
            duration: round_to_12(
                compiled.shot_duration * shots as f64 * compiled.runs.len() as f64,
            ),
            schedule: compiled,
            readout: read.readout,
        })
    }

    /// Refuses a circuit that needs a frame or a pulse the calibration lacks
    fn check_calibration(&self, read: &ReadCircuit) -> Result<(), CircuitError> {
        for frame in &read.frames {
            self.check_frame(frame)?;
        }
        for need in &read.needs {
            self.check_calibrated_qubits(need)?;
            self.check_coupler(need)?;
        }
        Ok(())
    }

    /// Requires the frame to be one of the device's calibrated ones
    fn check_frame(&self, frame: &str) -> Result<(), CircuitError> {
        if self.frame_frequencies.contains_key(frame) {
            return Ok(());
        }
        let mut names: Vec<&str> = self.frame_frequencies.keys().map(String::as_str).collect();
        names.sort_unstable();
        let names = if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        };
        Err(CircuitError::unsupported(format!(
            "frame {frame} is not one of the device's: {names}"
        )))
    }

    /// Requires the qubits a gate or measurement acts on to be calibrated for it
    fn check_calibrated_qubits(&self, need: &GateNeed) -> Result<(), CircuitError> {
        // a CZ plays on its coupler's flux and shifts the phases of its drives
        let is_read = need.kind == NeedKind::Read;
        for &qubit_id in &need.qubit_ids {
            let is_calibrated = match self.device.qubits.get(&qubit_id) {
                Some(qubit) if is_read => qubit.is_read(),
                Some(qubit) => qubit.is_driven(),
                None => false,
            };
            if !is_calibrated {
                return Err(CircuitError::unsupported(format!(
                    "qubit {} is not calibrated",
                    get_element_name(qubit_id)
                )));
            }
        }
        Ok(())
    }

    /// Requires the coupler a two-qubit gate needs
    fn check_coupler(&self, need: &GateNeed) -> Result<(), CircuitError> {
        if need.kind == NeedKind::Coupler
            && let [first, second] = need.qubit_ids[..]
            && self.device.get_coupler(first, second).is_none()
        {
            return Err(CircuitError::unsupported(format!(
                "qubits {} and {} have no coupler",
                get_element_name(first),
                get_element_name(second)
            )));
        }
        Ok(())
    }

    /// Refuses waveforms whose samples are not qrace-control's, which would be played at the wrong
    /// rate
    fn check_sample_time(&self, read: &ReadCircuit) -> Result<(), CircuitError> {
        let dt = self.config.general_config.dt;
        let plays = read.pulses.iter().any(|pulses| {
            pulses
                .operations
                .iter()
                .any(|op| matches!(op, PulseOperation::Play { .. }))
        });
        if (dt - 1e-9).abs() > 1e-9 * dt.abs().max(1e-9) && plays {
            return Err(CircuitError::unsupported(format!(
                "a block's samples are {} s apart, but qrace-control plays one a nanosecond",
                config::pyjson::float_repr(dt)
            )));
        }
        Ok(())
    }

    /// Compiles a circuit's program to each cluster's instructions
    fn compile_program(
        &self,
        circuit: &QasmCircuit,
        labels: Vec<String>,
        shots: u64,
        meas_level: i64,
    ) -> Result<CompiledProgram, CircuitError> {
        let timed = self
            .compile_timed_schedule(circuit, shots)
            .map_err(refuse_for_control)??;
        let shot_duration = get_shot_duration(&timed);
        let starts = labels.iter().map(|label| get_start(&timed, label));
        let starts = starts.collect();
        let schedules = if meas_level == RAW_MEAS_LEVEL {
            // a module records one trace at a time
            labels.iter().map(|label| trace(&timed, label)).collect()
        } else {
            vec![timed]
        };
        let mut runs = Vec::with_capacity(schedules.len());
        for schedule in &schedules {
            let compiled = qblox::compile(schedule, &self.hardware).map_err(refuse_for_control)?;
            runs.push(compiled.clusters);
        }
        Ok(CompiledProgram {
            qasm: circuit.qasm.clone(),
            labels,
            starts,
            runs,
            shot_duration,
        })
    }

    /// The circuit's timed schedule, run `shots` times
    // two layers of `Result`: the outer is qrace-control's error, for the caller to word, and the
    // inner one that is worded already
    fn compile_timed_schedule(
        &self,
        circuit: &QasmCircuit,
        shots: u64,
    ) -> Result<Result<TimedSchedule, CircuitError>, qrace_control::Error> {
        let Ok(repetitions) = u32::try_from(shots) else {
            // as the Python binding refuses them
            return Ok(Err(CircuitError::unsupported(format!(
                "qrace-control refuses the circuit: invalid input: 'repetitions' is {shots}, and \
                 must be from 0 to {}",
                u32::MAX
            ))));
        };
        let program = qasm::parse(&circuit.qasm)?;
        let mut options = ConversionOptions::default();
        options.includes.clone_from(&circuit.includes);
        options.time_step = Some(self.config.general_config.dt);
        options.loop_strategy = Some(LoopStrategy::Unrolled);
        options.device = Some(QuantumDevice::clone(&self.device_config));
        options.max_operations = Some(MAX_OPERATIONS);
        let mut converted = schedule::convert_to_schedule_with(&program, &options)?;
        converted.repetitions = repetitions;
        converted.check()?;
        Ok(Ok(schedule::compile_to_device(
            &converted,
            &self.device_config,
        )?))
    }
}

/// The seconds from the start of a shot, where the phase of each oscillator is zero, to the
/// acquisition of the label
fn get_start(timed: &TimedSchedule, label: &str) -> f64 {
    let mut operations = timed.operations.iter();
    operations
        .find(|operation| schedule::get_acq_label(&operation.operation) == Some(label))
        .map_or(0.0, |operation| {
            operation.time + qblox::SCHEDULE_START as f64 * 1e-9
        })
}

/// The schedule with the acquisition of the label recorded as a trace, and the others left out
///
/// Everything is still played, and when it was.
fn trace(timed: &TimedSchedule, label: &str) -> TimedSchedule {
    let mut traced = timed.clone();
    for operation in &mut traced.operations {
        let played = &mut operation.operation;
        let Some(acq_label) = schedule::get_acq_label(played) else {
            continue;
        };
        let duration = schedule::get_duration(played);
        *played = match (schedule::get_port(played), schedule::get_clock(played)) {
            (Some(port), Some(clock)) if acq_label == label => schedule::PulseOperation::Trace {
                duration,
                port: port.to_owned(),
                clock: clock.to_owned(),
                acq_label: label.to_owned(),
            },
            _ => schedule::PulseOperation::IdlePulse { duration },
        };
    }
    traced
}

/// Refuses circuits without acquisitions: their experiments have no results to save, which
/// would leave every other circuit's results without their own on reading them back
fn check_every_circuit_measures(
    circuits: &[QasmCircuit],
    experiments: &[CircuitExperiment<CompiledProgram>],
) -> Result<(), CircuitError> {
    let mut unmeasured = Vec::new();
    for (circuit, experiment) in circuits.iter().zip(experiments) {
        if experiment.readout.measurements.is_empty() {
            unmeasured.push(circuit.name.as_str());
        }
    }
    if unmeasured.is_empty() {
        return Ok(());
    }
    Err(CircuitError::unsupported(format!(
        "circuits {} measure no qubit",
        unmeasured.join(", ")
    )))
}

/// The refusal of a circuit qrace-control does not compile
fn refuse_for_control(error: qrace_control::Error) -> CircuitError {
    CircuitError::unsupported(format!("qrace-control refuses the circuit: {error}"))
}

/// The seconds a shot takes: to the end of the longest of the operations, as the Python
/// binding's duration is
fn get_shot_duration(timed: &TimedSchedule) -> f64 {
    let mut longest: f64 = 0.0;
    for operation in &timed.operations {
        let end = operation.time + schedule::get_duration(&operation.operation);
        longest = longest.max(end);
    }
    longest
}

/// `round(value, 12)`, which rounds the value's exact decimal expansion
fn round_to_12(value: f64) -> f64 {
    format!("{value:.12}").parse().unwrap_or(value)
}
