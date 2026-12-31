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

//! How a job's circuits are measured: its meas_level and meas_return

use serde::{Deserialize, Serialize};

use crate::libs::results::{ResultsError, invalid};

/// How far measurements are processed: not at all, to IQ points or to states
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "i64", into = "i64")]
pub enum MeasLevel {
    Raw = 0,
    Integrated = 1,
    Discriminated = 2,
}

// serde reads and writes a `MeasLevel` through this pair of conversions, as its number.
impl TryFrom<i64> for MeasLevel {
    type Error = String;

    /// The kind of this number
    fn try_from(value: i64) -> Result<Self, String> {
        match value {
            0 => Ok(Self::Raw),
            1 => Ok(Self::Integrated),
            2 => Ok(Self::Discriminated),
            _ => Err(format!("{value} is not a valid MeasLvl")),
        }
    }
}

impl From<MeasLevel> for i64 {
    fn from(value: MeasLevel) -> Self {
        value as i64
    }
}

/// Whether the measurements of all shots are averaged or returned shot by shot
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "i64", into = "i64")]
pub enum MeasReturn {
    Appended = 0,
    Averaged = 1,
}

// serde reads and writes a `MeasReturn` through this pair of conversions, as its number.
impl TryFrom<i64> for MeasReturn {
    type Error = String;

    /// The kind of this number
    fn try_from(value: i64) -> Result<Self, String> {
        match value {
            0 => Ok(Self::Appended),
            1 => Ok(Self::Averaged),
            _ => Err(format!("{value} is not a valid MeasRet")),
        }
    }
}

impl MeasReturn {
    /// The meas_return of this name
    pub fn from_name(name: &str) -> Result<Self, ResultsError> {
        match name.to_lowercase().as_str() {
            "avg" | "average" | "averaged" => Ok(Self::Averaged),
            "single" | "append" | "appended" => Ok(Self::Appended),
            other => Err(invalid(format!("'{other}'"))),
        }
    }

    /// Its name in a job's params and results: `avg` or `single`
    pub fn get_name(self) -> &'static str {
        match self {
            Self::Appended => "single",
            Self::Averaged => "avg",
        }
    }
}

impl From<MeasReturn> for i64 {
    fn from(value: MeasReturn) -> Self {
        value as i64
    }
}

/// The measurement settings of a job's experiments
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeConfig {
    pub meas_level: MeasLevel,
    pub meas_return: MeasReturn,
    pub shots: u64,
}

impl NativeConfig {
    /// The native config of a gate-level job, which returns every shot of its discriminated
    /// measurements, whatever its meas_return
    pub fn from_circuit_job_params(
        meas_level: i64,
        meas_return: &str,
        shots: u64,
    ) -> Result<Self, ResultsError> {
        let meas_return = if meas_level == MeasLevel::Discriminated as i64 {
            "single"
        } else {
            meas_return
        };
        Self::from_measurement_settings(meas_level, meas_return, shots)
    }

    /// The native config of a job's meas_level, 0, 1 or 2, and meas_return, by name
    pub fn from_measurement_settings(
        meas_level: i64,
        meas_return: &str,
        shots: u64,
    ) -> Result<Self, ResultsError> {
        Ok(Self {
            meas_level: MeasLevel::try_from(meas_level).map_err(invalid)?,
            meas_return: MeasReturn::from_name(meas_return)?,
            shots,
        })
    }
}
