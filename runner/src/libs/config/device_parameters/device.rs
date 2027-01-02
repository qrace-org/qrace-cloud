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

//! The device's information, as the runner sends it to the cloud

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::config::{PulseLimits, RunnerConfig};
use crate::libs::config::ConfigError;

/// The gates a gate-level job's circuits are transpiled to; cz too on a device with couplers
pub const GATE_LEVEL_BASIS_GATES: [&str; 7] = ["rz", "sx", "x", "rx", "measure", "reset", "delay"];

/// The device's information; the cloud keeps only these fields
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub version: String,
    pub number_of_qubits: i64,
    pub last_online: Option<String>,
    pub is_online: bool,
    pub basis_gates: Vec<String>,
    pub coupling_map: Vec<(usize, usize)>,
    pub coordinates: Vec<(i64, i64)>,
    pub is_simulator: bool,
    /// the name of the real device that it is the digital twin of
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin_of: Option<String>,
    pub coupling_dict: IndexMap<String, Value>,
    pub characterized: bool,
    pub open_pulse: bool,
    /// whether users of the cloud may book it for calibration; its settings say so, not its config
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_calibration_allowed: bool,
    pub meas_map: Vec<Vec<i64>>,
    pub description: Option<String>,
    pub number_of_couplers: i64,
    pub number_of_resonators: i64,
    pub dt: Option<f64>,
    pub dtm: Option<f64>,
    pub qubit_ids: Vec<String>,
    pub meas_lo_freq: Option<Vec<i64>>,
    pub qubit_lo_freq: Option<Vec<i64>>,
    pub gates: Option<IndexMap<String, Map<String, Value>>>,
    pub is_active: Option<bool>,
    pub qubit_ids_coupler_map: Vec<((i64, i64), i64)>,
    /// what its pulse-level jobs may play; none for a device that refuses them
    pub pulse_limits: Option<PulseLimits>,
    /// how many days it keeps a job that has ended; its settings say so, not its config
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_days: Option<i64>,
    /// how many days it keeps a booking after its end; none keeps it for good
    #[serde(skip_serializing_if = "Option::is_none")]
    pub past_booking_days: Option<i64>,
}

impl Device {
    /// The device's information in the runner config
    pub fn from_config(config: &RunnerConfig) -> Result<Self, ConfigError> {
        let general = &config.general_config;
        let device = &config.device_config;
        let mut basis_gates = GATE_LEVEL_BASIS_GATES.map(str::to_owned).to_vec();
        if !device.coupling_dict.is_empty() {
            basis_gates.push("cz".to_owned());
        }
        Ok(Self {
            name: general.name.clone(),
            version: general.version.clone(),
            number_of_qubits: general.num_qubits,
            last_online: Some(general.online_date.clone()),
            is_online: general.is_active,
            basis_gates,
            coupling_map: device.coupling_map()?,
            coordinates: device.coordinates.clone(),
            is_simulator: general.simulator,
            twin_of: general.twin_of.clone(),
            coupling_dict: get_coupling_dict(config),
            characterized: general.characterized,
            open_pulse: general.open_pulse,
            is_calibration_allowed: false,
            meas_map: device.meas_map.clone(),
            description: Some(general.description.clone()),
            number_of_couplers: general.num_couplers,
            number_of_resonators: general.num_resonators,
            dt: Some(general.dt),
            dtm: Some(general.dtm),
            qubit_ids: device.qubit_ids.clone(),
            meas_lo_freq: None,
            qubit_lo_freq: None,
            gates: Some(config.gates.clone()),
            is_active: Some(general.is_active),
            qubit_ids_coupler_map: device.qubit_ids_coupler_map(),
            pulse_limits: config.pulse_limits.clone(),
            job_days: None,
            past_booking_days: None,
        })
    }
}

/// The device config's coupling_dict, each coupler's qubits as a list
fn get_coupling_dict(config: &RunnerConfig) -> IndexMap<String, Value> {
    let mut coupling_dict = IndexMap::new();
    for (coupler, (first, second)) in &config.device_config.coupling_dict {
        let qubits = vec![Value::from(first.clone()), second.clone().into()];
        coupling_dict.insert(coupler.clone(), qubits.into());
    }
    coupling_dict
}
