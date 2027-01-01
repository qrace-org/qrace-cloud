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

//! The check of an uploaded job's circuits, which the API makes before it takes the job

use serde_json::{Value, json};

use crate::libs::circuits::circuit::CircuitJobParams;
use crate::libs::circuits::limits::{check_pulse_limits, get_calibrated_frame_frequencies};
use crate::libs::circuits::reading::{
    MAX_OPERATIONS, ReadCircuit, ReadingContext, check_trace_count,
};
use crate::libs::circuits::refusal::{CircuitError, Refusal};
use crate::libs::config::device_parameters::RunnerConfig;

/// The most operations that the circuits of one check may have together
const MAX_CHECK_OPERATIONS: u64 = 10 * MAX_OPERATIONS;

/// Why an uploaded job is not taken
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UploadError {
    /// a circuit the device does not take: 422
    #[error("{message}")]
    InvalidCircuit {
        message: String,
        circuit_index: usize,
        line: Option<u32>,
        column: Option<u32>,
    },
    /// pulse-level content in a job whose project may not send it: 403
    #[error("the job's project, or the laboratory of the device, allows no pulses")]
    PulseNotAllowed,
    /// a job beyond the device's limits, as for its pulses: 400
    #[error("{0}")]
    BeyondLimit(String),
    /// an error the Python backend answers with 500 "Unexpected server error"
    #[error("{0}")]
    Internal(String),
}

impl UploadError {
    /// The response's status code
    pub fn status(&self) -> u16 {
        match self {
            Self::InvalidCircuit { .. } => 422,
            Self::PulseNotAllowed => 403,
            Self::BeyondLimit(_) => 400,
            Self::Internal(_) => 500,
        }
    }

    /// The `detail` of the response's body
    pub fn detail(&self) -> Value {
        match self {
            Self::InvalidCircuit {
                message,
                circuit_index,
                line,
                column,
            } => json!({
                "message": message,
                "circuit_index": circuit_index,
                "line": line,
                "column": column,
            }),
            Self::Internal(_) => "Unexpected server error".into(),
            other => other.to_string().into(),
        }
    }
}

/// Refuses a job whose circuits the device does not take, as for their gates, qubits or
/// couplers, or a pulse-level job its project may not send or beyond the device's limits; what
/// the calibration holds, as which qubits are calibrated, is left to the job's preprocessing, as
/// the device may be recalibrated before it runs
///
/// This needs the stack of a [`CircuitPool`](crate::libs::circuits::CircuitPool) thread.
pub fn check_upload(
    config: &RunnerConfig,
    params: &CircuitJobParams,
    is_pulse_allowed: bool,
) -> Result<(), UploadError> {
    let circuits = read_circuits(config, params).collect::<Result<_, _>>()?;
    check_job(config, params, circuits, is_pulse_allowed)
}

/// Finds all that [`check_upload`] would refuse a job for: what is wrong with each circuit, or
/// else with the job
///
/// It stops after `MAX_CHECK_OPERATIONS`, and before the next circuit once `is_wanted` says that it
/// is not to go on. It has the faults of the circuits it has read then, and is refused if there are
/// none.
///
/// This needs the stack of a [`CircuitPool`](crate::libs::circuits::CircuitPool) thread.
pub fn find_faults(
    config: &RunnerConfig,
    params: &CircuitJobParams,
    is_pulse_allowed: bool,
    is_wanted: impl Fn() -> bool,
) -> Result<Vec<UploadError>, UploadError> {
    let mut circuits = Vec::new();
    let mut faults = Vec::new();
    let mut num_operations = 0;
    let mut reads = read_circuits(config, params);
    while num_operations < MAX_CHECK_OPERATIONS
        && is_wanted()
        && let Some(read) = reads.next()
    {
        match read {
            Ok(circuit) => {
                num_operations += circuit.num_operations;
                circuits.push(circuit);
            }
            Err(fault) => {
                // how far it was read is not known, so it counts as the longest
                num_operations += MAX_OPERATIONS;
                faults.push(fault);
            }
        }
    }
    if !faults.is_empty() {
        return Ok(faults);
    }
    let is_whole = circuits.len() == params.circuits.len();
    match check_job(config, params, circuits, is_pulse_allowed) {
        Err(fault) => Ok(vec![fault]),
        Ok(()) if is_whole => Ok(faults),
        Ok(()) => Err(UploadError::BeyondLimit(
            "the circuits are too large to check together: check fewer at a time".to_owned(),
        )),
    }
}

/// Reads each circuit for the device, or says why it does not take it
fn read_circuits(
    config: &RunnerConfig,
    params: &CircuitJobParams,
) -> impl Iterator<Item = Result<ReadCircuit, UploadError>> {
    let reading = ReadingContext::new(config);
    let circuits = params.circuits.iter().enumerate();
    circuits.map(move |(index, circuit)| {
        reading.read(circuit).map_err(|error| match error {
            CircuitError::Unsupported(refusal) => refuse_circuit(index, refusal),
            CircuitError::Internal(message) => UploadError::Internal(message),
        })
    })
}

/// Refuses a job for what its circuits, each of which the device takes, are together
fn check_job(
    config: &RunnerConfig,
    params: &CircuitJobParams,
    circuits: Vec<ReadCircuit>,
    is_pulse_allowed: bool,
) -> Result<(), UploadError> {
    check_trace_count(&circuits, params).map_err(refuse_job)?;
    if circuits.iter().all(|circuit| circuit.pulses.is_none()) {
        return Ok(());
    }
    if !is_pulse_allowed {
        return Err(UploadError::PulseNotAllowed);
    }
    check_uploaded_limits(config, params, &circuits)?;
    refuse_unrunnable(circuits)
}

/// The error of the job's circuit at the index
fn refuse_circuit(circuit_index: usize, refusal: Refusal) -> UploadError {
    UploadError::InvalidCircuit {
        message: refusal.message,
        circuit_index,
        line: refusal.line,
        column: refusal.column,
    }
}

/// Refuses a pulse-level job beyond the device's limits
fn check_uploaded_limits(
    config: &RunnerConfig,
    params: &CircuitJobParams,
    circuits: &[ReadCircuit],
) -> Result<(), UploadError> {
    let frequencies = get_calibrated_frame_frequencies(config)
        .map_err(|error| UploadError::Internal(error.to_string()))?;
    check_pulse_limits(
        circuits
            .iter()
            .map(|circuit| circuit.get_played_pulses(params)),
        config.pulse_limits.as_ref(),
        &frequencies,
    )
    .map_err(refuse_job)
}

/// The error of a job beyond a limit
fn refuse_job(error: CircuitError) -> UploadError {
    match error {
        CircuitError::Unsupported(refusal) => UploadError::BeyondLimit(refusal.message),
        CircuitError::Internal(message) => UploadError::Internal(message),
    }
}

/// Refuses the first circuit that the limits let through and cannot run all the same
fn refuse_unrunnable(circuits: Vec<ReadCircuit>) -> Result<(), UploadError> {
    for (index, circuit) in circuits.into_iter().enumerate() {
        if let Some(message) = circuit.refusal {
            return Err(refuse_circuit(index, Refusal::new(message)));
        }
    }
    Ok(())
}
