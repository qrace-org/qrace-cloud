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

//! The device's calibration from the tuner's device state, by way of the calibration seed that the
//! tuner writes of it

use std::collections::{BTreeMap, BTreeSet};

use qrace_backend_config::device_parameters::{
    BackendConfig, CalibrationConfig, CouplerCalibration, DeviceCalibration,
};
use qrace_tuner::DeviceState;
use serde_json::Value;

use crate::CalibratorError;

/// Gets the device's calibration from the tuner's device state
///
/// `coupler_roles` are each coupler's control and target qubits, by its name; one without
/// takes the order of its name. `tuned_couplers` are those the tuner calibrated; the
/// others keep the calibration the device has; all of the state's if none.
pub fn get_calibration(
    state: &DeviceState,
    backend_config: &BackendConfig,
    coupler_roles: &BTreeMap<String, (String, String)>,
    tuned_couplers: Option<&BTreeSet<String>>,
) -> Result<DeviceCalibration, CalibratorError> {
    let is_tuned = |name: &str| match tuned_couplers {
        Some(couplers) => couplers.contains(name),
        None => state.couplers.contains_key(name),
    };
    let coupler_ids = index_coupler_ids(backend_config)?;
    let mut tuned_state = state.clone();
    tuned_state
        .couplers
        .retain(|name, _| coupler_ids.contains_key(name) && is_tuned(name));
    set_coupler_roles(&mut tuned_state, coupler_roles)?;

    let mut calibration = read_calibration(&tuned_state, backend_config)?;
    let mut couplers = calibration.couplers.unwrap_or_default();
    for coupler in &mut couplers {
        let name = coupler.full_name.as_deref().unwrap_or_default();
        coupler.id = coupler_ids.get(name).copied();
        coupler.short_name = coupler.id.map(|id| format!("u{id}"));
    }
    couplers.extend(collect_kept_couplers(backend_config, is_tuned)?);
    couplers.sort_by_key(|coupler| coupler.id);
    calibration.couplers = Some(couplers);
    Ok(calibration)
}

/// Each coupler's id, by its qubits' names joined as the tuner names it
fn index_coupler_ids(
    backend_config: &BackendConfig,
) -> Result<BTreeMap<String, i64>, CalibratorError> {
    let mut coupler_ids = BTreeMap::new();
    for (key, (first, second)) in &backend_config.device_config.coupling_dict {
        let id = key
            .trim_start_matches('u')
            .parse()
            .map_err(|_| CalibratorError::Invalid(format!("{key} is not u and a number")))?;
        coupler_ids.insert(format!("{first}_{second}"), id);
    }
    Ok(coupler_ids)
}

/// Sets which qubit of each coupler is the control and which the target
fn set_coupler_roles(
    state: &mut DeviceState,
    coupler_roles: &BTreeMap<String, (String, String)>,
) -> Result<(), CalibratorError> {
    for (name, record) in &mut state.couplers {
        let role = match coupler_roles.get(name) {
            Some(role) => Some(role.clone()),
            None => parse_role(name),
        };
        let (control_qubit, target_qubit) = role.ok_or_else(|| {
            CalibratorError::Invalid(format!("{name} is not two qubits' names joined by _"))
        })?;
        record.insert("control_qubit".to_owned(), control_qubit.into());
        record.insert("target_qubit".to_owned(), target_qubit.into());
    }
    Ok(())
}

/// The control and target qubits of a coupler named after them, as `q12_q13`
fn parse_role(name: &str) -> Option<(String, String)> {
    let (first, rest) = name.split_once('_')?;
    let second = match rest.split_once('_') {
        Some((second, _)) => second,
        None => rest,
    };
    Some((first.to_owned(), second.to_owned()))
}

/// Reads the calibration of the seed that the tuner writes of a state. A qubit whose states were not told apart is
/// refused, as its measurements could not be counted.
fn read_calibration(
    state: &DeviceState,
    backend_config: &BackendConfig,
) -> Result<DeviceCalibration, CalibratorError> {
    let refuse = |reason: String| CalibratorError::Invalid(format!("the tuner's seed: {reason}"));
    let seed: Value =
        toml::from_str(&state.to_calibration_seed()?).map_err(|error| refuse(error.to_string()))?;
    let config = CalibrationConfig::from_value(&seed["calibration_config"])
        .map_err(|error| refuse(error.to_string()))?;
    let lda = &seed["calibration_config"]["discriminators"]["lda"];
    if let Some(name) = state.transmons.keys().find(|name| lda.get(name).is_none()) {
        return Err(refuse(format!("the states of {name} were not told apart")));
    }
    let seeded_config = BackendConfig {
        calibration_config: Some(config),
        ..backend_config.clone()
    };
    Ok(DeviceCalibration::from_config(&seeded_config)?)
}

/// The calibrations that the device has of the couplers that were not tuned
fn collect_kept_couplers(
    backend_config: &BackendConfig,
    is_tuned: impl Fn(&str) -> bool,
) -> Result<Vec<CouplerCalibration>, CalibratorError> {
    if backend_config.calibration_config.is_none() {
        return Ok(Vec::new());
    }
    let mut couplers = DeviceCalibration::from_config(backend_config)?
        .couplers
        .unwrap_or_default();
    couplers.retain(|coupler| !coupler.full_name.as_deref().is_some_and(&is_tuned));
    Ok(couplers)
}
