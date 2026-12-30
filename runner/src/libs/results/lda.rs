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

//! The linear discrimination of IQ points into states, with the calibration's coefficients

use num_complex::Complex64;
use serde_json::Value;

use crate::libs::config::device_parameters::DeviceCalibration;
use crate::libs::results::{ResultsError, invalid};

/// The state, 0 or 1, of each IQ point of the qubit, by its LDA discriminator
pub fn apply_linear_discriminator(
    calibration: &DeviceCalibration,
    qubit_id: i64,
    iq_points: &[Complex64],
) -> Result<Vec<u8>, ResultsError> {
    let (name, lda) = find_discriminator(calibration, qubit_id)?;
    let coef_0 = read_coefficient(lda, &name, "coef_0")?;
    let coef_1 = read_coefficient(lda, &name, "coef_1")?;
    let intercept = read_coefficient(lda, &name, "intercept")?;
    Ok(iq_points
        .iter()
        .map(|point| u8::from(point.re * coef_0 + point.im * coef_1 + intercept > 0.0))
        .collect())
}

/// The qubit's LDA discriminator, and the name the calibration gives the qubit
// The returned `&Value` borrows from the calibration rather than copying it.
fn find_discriminator(
    calibration: &DeviceCalibration,
    qubit_id: i64,
) -> Result<(String, &Value), ResultsError> {
    let lda_of_qubits = match &calibration.discriminators {
        Some(discriminators) => discriminators.get("lda"),
        None => None,
    };
    let discriminators = lda_of_qubits.ok_or_else(|| invalid("'lda'"))?;
    // qubits are named with two digits, q06, but a seed may have written q6
    let padded = format!("q{qubit_id:02}");
    let name = if discriminators.get(&padded).is_some() {
        padded
    } else {
        format!("q{qubit_id}")
    };
    match discriminators.get(&name) {
        Some(lda) => Ok((name, lda)),
        None => Err(invalid(format!("'{name}'"))),
    }
}

/// A number of the discriminator of the qubit `name`
fn read_coefficient(lda: &Value, name: &str, key: &str) -> Result<f64, ResultsError> {
    match lda.get(key).map(Value::as_f64) {
        Some(Some(number)) => Ok(number),
        _ => Err(invalid(format!(
            "'{key}' of {name}'s discriminator is not a number"
        ))),
    }
}
