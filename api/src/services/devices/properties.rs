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

//! What a runner tells of its device.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use utoipa::ToSchema;

/// What a device is, as its runner tells. What this version of the cloud does not know is passed on as it came.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Properties {
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub number_of_qubits: u32,
    /// Whether it simulates a chip.
    pub is_simulator: bool,
    /// The name of the real device, if it is the digital twin of one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin_of: Option<String>,
    /// The names of its qubits: a circuit's qubit 0 is the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qubit_ids: Option<Vec<String>>,
    /// The names of its gates.
    pub basis_gates: Vec<String>,
    /// The pairs of qubits that have a gate, by their indices.
    pub coupling_map: Vec<(u32, u32)>,
    /// Where each qubit is on the chip.
    pub coordinates: Vec<(i64, i64)>,
    /// Whether its jobs may have pulses of their own.
    pub open_pulse: bool,
    /// Whether users with leave may book it for calibration.
    #[serde(default)]
    pub is_calibration_allowed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulse_limits: Option<PulseLimits>,
    /// How many days its runner keeps a job that has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_days: Option<i64>,
    /// How many days its runner keeps a booking after its end. Without it, for good.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub past_booking_days: Option<i64>,
    #[serde(flatten)]
    pub others: Map<String, Value>,
}

impl Properties {
    /// What is known of a device whose runner has told nothing yet.
    #[must_use]
    pub(crate) fn unknown(name: String) -> Self {
        Self {
            name,
            version: String::new(),
            description: None,
            number_of_qubits: 0,
            is_simulator: false,
            twin_of: None,
            qubit_ids: None,
            basis_gates: Vec::new(),
            coupling_map: Vec::new(),
            coordinates: Vec::new(),
            open_pulse: false,
            is_calibration_allowed: false,
            pulse_limits: None,
            job_days: None,
            past_booking_days: None,
            others: Map::new(),
        }
    }
}

/// What the pulses of a job may be. A kind of frame that is left out of a limit by kind may not be played on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PulseLimits {
    /// The largest amplitude by kind of frame, as a fraction of full scale.
    pub max_amplitude: BTreeMap<String, f64>,
    /// How far a frame may move from its calibrated frequency, in hertz.
    pub max_frequency_offset: f64,
    /// The energy on one frame in one shot, by kind of frame, in seconds at full scale squared.
    pub max_energy_per_shot: BTreeMap<String, f64>,
    /// The energy on one frame in the whole job, by kind of frame, in seconds at full scale squared.
    pub max_energy_per_job: BTreeMap<String, f64>,
    /// The seconds of a circuit's pulses in one shot.
    pub max_pulse_duration: f64,
    pub max_samples_per_waveform: u64,
    /// The seconds of one capture.
    pub max_capture_duration: f64,
}

/// What the last calibration of a device found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Calibration {
    /// The name of the device.
    pub name: String,
    pub version: String,
    /// When it was calibrated, in ISO 8601.
    pub last_calibrated: String,
    /// The values of each qubit, in no promised order: `name` says which it is. There may be more than the device has in
    /// `qubit_ids`.
    #[schema(value_type = Vec<CalibratedPart>)]
    pub qubits: Vec<Map<String, Value>>,
    /// The values of each readout resonator, in no promised order: `name` says which it is.
    #[serde(default)]
    #[schema(value_type = Option<Vec<CalibratedPart>>)]
    pub resonators: Option<Vec<Map<String, Value>>>,
    /// The values of each coupler, in no promised order: `short_name` says which it is.
    #[serde(default)]
    #[schema(value_type = Option<Vec<CalibratedCoupler>>)]
    pub couplers: Option<Vec<Map<String, Value>>>,
    #[serde(flatten)]
    pub others: Map<String, Value>,
}

/// The values of a qubit or a readout resonator, as the API describes them. They are passed on as they come.
#[derive(Debug, Serialize, ToSchema)]
pub struct CalibratedPart {
    /// The name of the qubit, as in the device's `qubit_ids`.
    pub name: Option<String>,
    /// The number in the name.
    pub id: Option<i64>,
    /// Each value by its name, such as `frequency`, `t1_decoherence` or `readout_assignment_error`.
    #[serde(flatten)]
    pub values: BTreeMap<String, FoundValue>,
}

/// The values of a coupler, as the API describes them. They are passed on as they come.
#[derive(Debug, Serialize, ToSchema)]
pub struct CalibratedCoupler {
    /// Its name, such as `u0`.
    pub short_name: Option<String>,
    /// The names of its qubits, joined by an underscore.
    pub full_name: Option<String>,
    pub control_qubit: Option<String>,
    pub target_qubit: Option<String>,
    /// The number in the name.
    pub id: Option<i64>,
    /// Each value by its name, such as `cz_pulse_amplitude`.
    #[serde(flatten)]
    pub values: BTreeMap<String, FoundValue>,
}

/// A value, or nothing where the calibration has none.
#[derive(Debug, Serialize, ToSchema)]
pub struct FoundValue(pub Option<CalibratedValue>);

/// A value that a calibration found.
#[derive(Debug, Serialize, ToSchema)]
pub struct CalibratedValue {
    /// A number, or a text such as that of `pulse_type`.
    pub value: Value,
    /// The unit, such as `Hz`, or nothing.
    pub unit: String,
    /// When it was found, in ISO 8601.
    pub date: Option<String>,
}
