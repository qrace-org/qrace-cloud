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

//! The device's parameters: its runner config, properties and calibration

mod calibration;
mod chip;
mod config;
mod device;
mod recipes;

pub use calibration::{
    CalibrationValue, CouplerCalibration, DeviceCalibration, FrameKind, GateDefcal, PulseFrame,
    QubitCalibration, ResonatorCalibration, Scalar, save_calibration_seed,
};
pub use chip::{ChipConfig, ChipCoupler, ChipQubit, ChipResonator, SimulatorConfig};
pub use config::{
    CalibrationConfig, DeviceConfig, GeneralConfig, PhaseDirection, PulseLimits, RunnerConfig,
};
pub use device::{Device, GATE_LEVEL_BASIS_GATES};
pub use recipes::Recipe;

use serde_json::Value;

use crate::libs::config::{ConfigError, pyjson};

/// The TOML value as JSON's; a float that is not finite is its name, which reads as it, and
/// a date or time is its text
pub(crate) fn toml_to_json(value: toml::Value) -> Value {
    match value {
        toml::Value::String(text) => text.into(),
        toml::Value::Integer(number) => number.into(),
        toml::Value::Float(number) if number.is_finite() => number.into(),
        toml::Value::Float(number) => pyjson::float_repr(number).into(),
        toml::Value::Boolean(flag) => flag.into(),
        toml::Value::Datetime(time) => time.to_string().into(),
        toml::Value::Array(items) => items.into_iter().map(toml_to_json).collect(),
        toml::Value::Table(table) => Value::Object(
            table
                .into_iter()
                .map(|(key, value)| (key, toml_to_json(value)))
                .collect(),
        ),
    }
}

/// Reads a TOML file as JSON's values; none where the file is missing
pub(crate) fn read_toml(file: &std::path::Path) -> Result<Option<Value>, ConfigError> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(ConfigError::io(file, error)),
    };
    let table: toml::Table =
        toml::from_str(&text).map_err(|error| ConfigError::parse(file, error))?;
    Ok(Some(toml_to_json(toml::Value::Table(table))))
}
