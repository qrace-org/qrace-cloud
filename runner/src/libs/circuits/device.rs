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

//! The pulses of a device's gates on the qrace-control executor, from its calibration

use std::collections::BTreeSet;

use indexmap::IndexMap;
use serde_json::Value;

use crate::libs::circuits::limits::get_calibrated_frame_frequencies;
use crate::libs::config::ConfigError;
use crate::libs::config::device_parameters::{
    CalibrationValue, CouplerCalibration, DeviceCalibration, PhaseDirection, QubitCalibration,
    ResonatorCalibration, RunnerConfig, Scalar,
};

/// A Qblox sequencer's grid, which the calibration's durations are rounded to
pub const TIMEGRID: f64 = 4e-9;
/// How long a reset idles a transmon
pub const RESET_DURATION: f64 = 300e-6;
/// How long every shot starts idle, for the transmons to relax
pub const RELAXATION_DURATION: f64 = 500e-6;
/// The standard deviations a DRAG pulse's duration spans
pub(crate) const DRAG_NR_SIGMA: f64 = 4.0;

/// A calibration the device's pulses cannot be got from
#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// what the Python backend raises as a `ValueError` or an `OverflowError`
    #[error("{0}")]
    Value(String),
}

/// A transmon's calibrated pulses, each in seconds, hertz and parts of full scale; none where
/// the calibration lacks one
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Qubit {
    /// its name in the hardware config, e.g. q06
    pub name: String,
    pub frequency: Option<f64>,
    pub amp180: Option<f64>,
    /// of its pi pulse, on the grid
    pub duration: Option<f64>,
    /// its DRAG coefficient, in seconds
    pub beta: f64,
    pub readout_frequency: Option<f64>,
    pub readout_amplitude: Option<f64>,
    pub readout_duration: Option<f64>,
    /// how long after the readout pulse starts its integration does, on the grid
    pub acq_delay: f64,
    pub integration_time: Option<f64>,
}

impl Qubit {
    /// Whether its pi pulse is calibrated
    pub fn is_driven(&self) -> bool {
        self.frequency.is_some() && self.amp180.is_some() && self.duration.is_some()
    }

    /// Whether its readout is calibrated
    pub fn is_read(&self) -> bool {
        self.readout_frequency.is_some()
            && self.readout_amplitude.is_some()
            && self.readout_duration.is_some()
            && self.integration_time.is_some()
    }
}

/// A coupler's calibrated CZ: a wait, a soft square pulse on its flux line at its frequency,
/// a wait again, then a phase correction of each of its transmons
#[derive(Debug, Clone, PartialEq)]
pub struct Coupler {
    /// e.g. q06_q07, its parent first
    pub name: String,
    pub parent: i64,
    pub child: i64,
    pub frequency: f64,
    pub amplitude: f64,
    pub duration: f64,
    pub wait: f64,
    /// in radians
    pub parent_phase: f64,
    pub child_phase: f64,
}

/// The calibrated pulses of a device's transmons and couplers
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Device {
    /// by the number in the qubit's id
    pub qubits: IndexMap<i64, Qubit>,
    /// by the numbers of parent and child
    pub couplers: IndexMap<(i64, i64), Coupler>,
}

impl Device {
    /// The coupler between two qubits, in either order
    pub fn get_coupler(&self, first: i64, second: i64) -> Option<&Coupler> {
        self.couplers
            .get(&(first, second))
            .or_else(|| self.couplers.get(&(second, first)))
    }
}

/// The name of the qubit's transmon in the hardware config, e.g. q06 for qubit 6
pub fn get_element_name(qubit_id: i64) -> String {
    format!("q{qubit_id:02}")
}

/// The device's calibrated pulses, none of a device not calibrated
pub fn get_device(config: &RunnerConfig) -> Result<Device, DeviceError> {
    if config.calibration_config.is_none() {
        return Ok(Device::default());
    }
    let calibration = DeviceCalibration::from_config(config)?;
    let qubits = read_qubits(&calibration)?;
    let couplers = read_couplers(&calibration, &qubits)?;
    Ok(Device { qubits, couplers })
}

/// The calibrated frequency of each frame a job may play on; a frame of no calibrated
/// frequency, or of 0 Hz, is left out
pub fn get_frame_frequencies(config: &RunnerConfig) -> Result<IndexMap<String, f64>, DeviceError> {
    let mut frequencies = get_calibrated_frame_frequencies(config)?;
    frequencies.retain(|_, frequency| *frequency != 0.0 && !frequency.is_nan());
    Ok(frequencies)
}

/// Which way a positive phase shift moves the carrier at the transmon, from where its drive's
/// LO is: ahead when the LO is below its frequency; behind if the config or the frequency does
/// not say
pub fn get_default_phase_direction(
    name: &str,
    frequency: Option<f64>,
    hardware_config: Option<&Value>,
) -> PhaseDirection {
    if is_lo_below(name, frequency, hardware_config) == Some(true) {
        PhaseDirection::Ahead
    } else {
        PhaseDirection::Behind
    }
}

/// The qubits whose carrier a positive phase shift moves ahead, whose phase shifts are
/// negated: as the runner config says, or else as their LO is
pub fn get_ahead_qubits(
    device: &Device,
    config: &RunnerConfig,
    hardware_config: Option<&Value>,
) -> BTreeSet<i64> {
    let mut directions = IndexMap::new();
    for (name, direction) in &config.device_config.phase_directions {
        if let Some(id) = parse_qubit_name(name) {
            directions.insert(id, *direction);
        }
    }
    let mut ahead = BTreeSet::new();
    for (&id, qubit) in &device.qubits {
        let direction = match directions.get(&id) {
            Some(&direction) => direction,
            None => get_default_phase_direction(&qubit.name, qubit.frequency, hardware_config),
        };
        if direction == PhaseDirection::Ahead {
            ahead.insert(id);
        }
    }
    ahead
}

/// The duration on the sequencers' grid
pub fn to_timegrid(duration: f64) -> Result<f64, DeviceError> {
    Ok(to_whole(duration / TIMEGRID)? * TIMEGRID)
}

/// The number of a qubit's name, as q06
pub(crate) fn parse_qubit_name(name: &str) -> Option<i64> {
    name.trim_start_matches('q').trim().parse().ok()
}

/// The nearest whole number, halves to the even one, as Python's `round`
pub(crate) fn to_whole(value: f64) -> Result<f64, DeviceError> {
    if value.is_nan() {
        return Err(DeviceError::Value(
            "cannot convert float NaN to integer".to_owned(),
        ));
    }
    if value.is_infinite() {
        return Err(DeviceError::Value(
            "cannot convert float infinity to integer".to_owned(),
        ));
    }
    Ok(value.round_ties_even())
}

/// The calibrated value, as a number
pub(crate) fn get_value(value: Option<&CalibrationValue<f64>>) -> Option<f64> {
    value.map(|value| value.value)
}

/// The pulses of each qubit of the calibration that has an id
fn read_qubits(calibration: &DeviceCalibration) -> Result<IndexMap<i64, Qubit>, DeviceError> {
    let mut resonators = IndexMap::new();
    for resonator in calibration.resonators.iter().flatten() {
        resonators.insert(resonator.id, resonator);
    }
    let mut qubits = IndexMap::new();
    for qubit in &calibration.qubits {
        let Some(id) = qubit.id else {
            continue;
        };
        let resonator = resonators.get(&qubit.id).copied();
        qubits.insert(id, read_qubit(id, qubit, resonator)?);
    }
    Ok(qubits)
}

/// The pulses of a qubit's calibration and its resonator's
fn read_qubit(
    id: i64,
    calibration: &QubitCalibration,
    resonator: Option<&ResonatorCalibration>,
) -> Result<Qubit, DeviceError> {
    let duration = read_grid_duration(calibration.pi_pulse_duration.as_ref())?;
    let beta = match (get_value(calibration.pi_pulse_motzoi.as_ref()), duration) {
        (Some(motzoi), Some(duration)) => motzoi * duration / (2.0 * DRAG_NR_SIGMA),
        _ => 0.0,
    };
    let mut qubit = Qubit {
        name: get_element_name(id),
        frequency: get_value(calibration.frequency.as_ref()),
        amp180: get_value(calibration.pi_pulse_amplitude.as_ref()),
        duration,
        beta,
        ..Qubit::default()
    };
    if let Some(resonator) = resonator {
        qubit.readout_frequency = get_value(resonator.frequency.as_ref());
        qubit.readout_amplitude = get_value(resonator.pulse_amplitude.as_ref());
        qubit.readout_duration = read_grid_duration(resonator.pulse_duration.as_ref())?;
        qubit.acq_delay = read_grid_duration(resonator.acq_delay.as_ref())?.unwrap_or(0.0);
        qubit.integration_time = read_grid_duration(resonator.acq_integration_time.as_ref())?;
    }
    Ok(qubit)
}

/// A calibrated duration on the sequencers' grid
fn read_grid_duration(value: Option<&CalibrationValue<f64>>) -> Result<Option<f64>, DeviceError> {
    match get_value(value) {
        Some(duration) => Ok(Some(to_timegrid(duration)?)),
        None => Ok(None),
    }
}

/// The calibrated couplers between two of the qubits
fn read_couplers(
    calibration: &DeviceCalibration,
    qubits: &IndexMap<i64, Qubit>,
) -> Result<IndexMap<(i64, i64), Coupler>, DeviceError> {
    let mut couplers = IndexMap::new();
    for coupler in calibration.couplers.iter().flatten() {
        if let Some(settings) = read_coupler(coupler)?
            && qubits.contains_key(&settings.parent)
            && qubits.contains_key(&settings.child)
        {
            couplers.insert((settings.parent, settings.child), settings);
        }
    }
    Ok(couplers)
}

/// A coupler's CZ; none if it is not calibrated
fn read_coupler(coupler: &CouplerCalibration) -> Result<Option<Coupler>, DeviceError> {
    let (Some(full_name), Some(frequency)) = (
        coupler.full_name.as_deref().filter(|name| !name.is_empty()),
        coupler.frequency.as_ref(),
    ) else {
        return Ok(None);
    };
    let (parent, child) = parse_coupler_name(full_name)?;
    let (parent_phase, child_phase) = read_phases(coupler, parent)?;
    let duration = get_value(coupler.cz_pulse_duration_rise.as_ref()).unwrap_or(0.0)
        + get_value(coupler.cz_pulse_duration_constant.as_ref()).unwrap_or(0.0);
    let wait = get_value(coupler.cz_pulse_duration_before.as_ref()).unwrap_or(0.0);
    Ok(Some(Coupler {
        name: format!("{}_{}", get_element_name(parent), get_element_name(child)),
        parent,
        child,
        frequency: frequency.value,
        amplitude: get_value(coupler.cz_pulse_amplitude.as_ref()).unwrap_or(0.0),
        duration: to_timegrid(duration)?,
        wait: to_timegrid(wait)?,
        parent_phase,
        child_phase,
    }))
}

/// The numbers of a coupler's parent and child, from its name, as q06_q07
fn parse_coupler_name(full_name: &str) -> Result<(i64, i64), DeviceError> {
    let names: Vec<&str> = full_name.split('_').collect();
    let [parent, child] = names[..] else {
        return Err(DeviceError::Value(format!(
            "{full_name} does not name two qubits"
        )));
    };
    Ok((require_qubit_number(parent)?, require_qubit_number(child)?))
}

/// The number of a qubit's name, which must have one
fn require_qubit_number(name: &str) -> Result<i64, DeviceError> {
    parse_qubit_name(name).ok_or_else(|| {
        DeviceError::Value(format!("invalid literal for int() with base 10: '{name}'"))
    })
}

/// The phase corrections of the parent and the child, the calibration's being by control and
/// target
fn read_phases(coupler: &CouplerCalibration, parent: i64) -> Result<(f64, f64), DeviceError> {
    let control_phase = read_phase(coupler.control_rz_lambda.as_ref())?;
    let target_phase = read_phase(coupler.target_rz_lambda.as_ref())?;
    let control = coupler.control_qubit.as_deref().unwrap_or("None");
    if require_qubit_number(control)? == parent {
        Ok((control_phase, target_phase))
    } else {
        Ok((target_phase, control_phase))
    }
}

/// A rotation correction, none or NaN being no correction
fn read_phase(value: Option<&CalibrationValue<Scalar>>) -> Result<f64, DeviceError> {
    let phase = match value.map(|value| &value.value) {
        None => 0.0,
        Some(Scalar::Int(number)) => *number as f64,
        Some(Scalar::Float(number)) => *number,
        Some(Scalar::Str(text)) => text.trim().parse().map_err(|_| {
            DeviceError::Value(format!("could not convert string to float: '{text}'"))
        })?,
    };
    Ok(if phase.is_nan() { 0.0 } else { phase })
}

/// Whether the LO of the transmon's drive is below its frequency; none if not known
fn is_lo_below(
    name: &str,
    frequency: Option<f64>,
    hardware_config: Option<&Value>,
) -> Option<bool> {
    let frequency = frequency?;
    if frequency.is_nan() {
        return None;
    }
    let modulation = hardware_config?
        .get("hardware_options")?
        .get("modulation_frequencies")?
        .get(format!("{name}:mw-{name}.01"))?;
    if modulation.is_null() {
        return None;
    }
    match modulation.get("lo_freq") {
        Some(lo) if !lo.is_null() => Some(lo.as_f64()? < frequency),
        // without an LO, the intermediate frequency says which side it is on
        _ => {
            let intermediate = modulation.get("interm_freq").and_then(Value::as_f64);
            Some(intermediate.unwrap_or(0.0) > 0.0)
        }
    }
}
