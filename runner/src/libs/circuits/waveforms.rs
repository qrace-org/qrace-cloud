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

//! The samples of the gates' pulses, a nanosecond apart, as qblox-scheduler samples them: the
//! programs play them, and the published defcals give them

use std::f64::consts::PI;

use qrace_control::schedule::Complex64;

use crate::libs::circuits::device::{Coupler, DRAG_NR_SIGMA, DeviceError, Qubit, to_whole};
use crate::libs::config::pyjson::float_repr;

/// qrace-control plays a waveform of samples at one a nanosecond
pub const SAMPLE_TIME: f64 = 1e-9;
/// more samples than any calibrated pulse has, which are not allocated
const MAX_SAMPLES: f64 = 1e7;

/// The samples of the qubit's pi pulse: a DRAG pulse, its Gaussian cut off `DRAG_NR_SIGMA`
/// standard deviations each side and lowered by the average of its ends, as each of its parts
/// is
pub fn get_drag_samples(qubit: &Qubit) -> Result<Vec<Complex64>, DeviceError> {
    let (Some(duration), Some(amp180)) = (qubit.duration, qubit.amp180) else {
        return Ok(Vec::new());
    };
    let count = count_samples(duration)?;
    let sigma = duration / (2.0 * DRAG_NR_SIGMA);
    let middle = duration / 2.0;
    let variance = sigma * sigma;
    let times: Vec<f64> = (0..count)
        .map(|k| k as f64 * SAMPLE_TIME - middle)
        .collect();
    let mut gauss: Vec<f64> = times
        .iter()
        .map(|t| amp180 * (-0.5 * (t * t) / variance).exp())
        .collect();
    let mut derivative = Vec::with_capacity(count);
    for (t, g) in times.iter().zip(&gauss) {
        derivative.push(-qubit.beta * t / variance * g);
    }
    if count > 0 {
        lower_by_ends(&mut gauss);
        lower_by_ends(&mut derivative);
    }
    let mut samples = Vec::with_capacity(count);
    for (g, d) in gauss.into_iter().zip(derivative) {
        samples.push(Complex64::new(g, d));
    }
    Ok(samples)
}

/// The samples of the coupler's CZ pulse: a square convolved with a symmetric Hann window of
/// half its samples
pub fn get_soft_square_samples(coupler: &Coupler) -> Result<Vec<f64>, DeviceError> {
    let count = count_samples(coupler.duration)?;
    let samples = vec![coupler.amplitude; count];
    if count <= 1 {
        return Ok(samples);
    }
    let window = get_hann_window(count / 2);
    Ok(smooth(&samples, &window))
}

/// Samples as an OpenQASM array literal, each exactly as it is
pub fn format_samples(samples: &[Complex64]) -> String {
    let numbers: Vec<String> = samples
        .iter()
        .map(|sample| format_number(*sample))
        .collect();
    format!("{{{}}}", numbers.join(", "))
}

/// A number exactly, as Python writes a float, its imaginary part with im
pub fn format_number(value: Complex64) -> String {
    if value.im == 0.0 {
        return float_repr(value.re);
    }
    let sign = if value.im.is_sign_negative() {
        "-"
    } else {
        "+"
    };
    format!(
        "{} {sign} {}im",
        float_repr(value.re),
        float_repr(value.im.abs())
    )
}

/// Python's `sum` of floats, which compensates for what rounding loses
pub(crate) fn python_sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut values = values.into_iter();
    let Some(first) = values.next() else {
        return 0.0;
    };
    let (mut total, mut lost) = (0.0 + first, 0.0);
    for value in values {
        let next = total + value;
        lost += if total.abs() >= value.abs() {
            (total - next) + value
        } else {
            (value - next) + total
        };
        total = next;
    }
    if lost != 0.0 && lost.is_finite() {
        total += lost;
    }
    total
}

/// The samples of a pulse of the duration
fn count_samples(duration: f64) -> Result<usize, DeviceError> {
    let count = to_whole(duration / SAMPLE_TIME)?;
    if count > MAX_SAMPLES {
        return Err(DeviceError::Value(format!(
            "a pulse of {duration} s has too many samples"
        )));
    }
    Ok(count.max(0.0) as usize)
}

/// Lowers the samples by the average of the first and the last
fn lower_by_ends(samples: &mut [f64]) {
    let offset = (samples[0] + samples[samples.len() - 1]) / 2.0;
    for sample in samples {
        *sample -= offset;
    }
}

/// A symmetric Hann window of so many samples, one sample of 1 for a single one
fn get_hann_window(width: usize) -> Vec<f64> {
    if width <= 1 {
        return vec![1.0];
    }
    (0..width)
        .map(|k| 0.5 - 0.5 * (2.0 * PI * k as f64 / (width - 1) as f64).cos())
        .collect()
}

/// The samples convolved with the window, cut to the samples' number about its middle and
/// divided by the window's sum
fn smooth(samples: &[f64], window: &[f64]) -> Vec<f64> {
    let (count, width) = (samples.len(), window.len());
    let total = python_sum(window.iter().copied());
    let mut full = vec![0.0; count + width - 1];
    for (i, sample) in samples.iter().enumerate() {
        for (k, weight) in window.iter().enumerate() {
            full[i + k] += sample * weight;
        }
    }
    let start = (width - 1) / 2;
    full[start..start + count]
        .iter()
        .map(|value| value / total)
        .collect()
}
