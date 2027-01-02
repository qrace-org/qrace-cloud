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

//! A gate-level job and the acquisitions of its experiments

use indexmap::IndexMap;
use num_complex::Complex64;

use crate::libs::circuits::CircuitReadout;
use crate::libs::results::{MeasLevel, MeasReturn};

/// how many doubles numpy sums in one block, before it halves the array
const BLOCK_DOUBLES: usize = 128;

/// What an acquisition channel kept
#[derive(Debug, Clone, PartialEq)]
pub enum Acquisitions {
    /// the IQ point of each shot
    PerShot(Vec<Complex64>),
    /// the mean of the shots' IQ points
    Averaged(Complex64),
    /// the mean of the shots' signals, a value for each nanosecond
    Trace {
        values: Vec<Complex64>,
        /// the frequency in Hz that the signal is still at
        frequency: f64,
        /// the seconds from the start of a shot, where the oscillator of that frequency
        /// starts, to the first value
        start: f64,
    },
}

/// Each channel's acquisitions of one experiment, by the channel's number
pub type Dataset = IndexMap<u32, Acquisitions>;

/// A job's acquisitions and how they were measured, as its results file keeps them
#[derive(Debug, Clone, PartialEq)]
pub struct QuantumJob {
    pub tuid: String,
    pub meas_return: MeasReturn,
    pub meas_level: MeasLevel,
    /// where each experiment's acquisitions go, in the order of its experiments
    pub readouts: Vec<CircuitReadout>,
    pub job_id: String,
    /// the name of the device that ran it
    pub device: String,
    /// the name of the real device, if that is a digital twin
    pub twin_of: Option<String>,
    /// each experiment's acquisitions, by its name, in the experiments' order
    pub results: IndexMap<String, Dataset>,
    /// of each circuit
    pub shots: u64,
}

impl Acquisitions {
    /// The mean of the shots' points, summed as numpy sums them
    pub fn from_mean_of(values: &[Complex64]) -> Self {
        Self::Averaged(divide_as_numpy(pairwise_sum(values), values.len() as f64))
    }

    /// Every value it kept
    pub fn get_values(&self) -> &[Complex64] {
        match self {
            Self::PerShot(values) | Self::Trace { values, .. } => values,
            Self::Averaged(point) => std::slice::from_ref(point),
        }
    }
}

/// The sum over the count, to the last bit as numpy divides them
fn divide_as_numpy(sum: Complex64, count: f64) -> Complex64 {
    // numpy divides by the count as by a complex number with no imaginary part, which
    // multiplies by its rounded reciprocal
    let ratio = 0.0 / count;
    let scale = 1.0 / (count + 0.0 * ratio);
    Complex64::new(
        (sum.re + sum.im * ratio) * scale,
        (sum.im - sum.re * ratio) * scale,
    )
}

/// numpy's sum of a contiguous array of complex numbers: pairwise, eight doubles at a time,
/// so that the same points have the same mean to the last bit
fn pairwise_sum(values: &[Complex64]) -> Complex64 {
    // the shape of these sums decides the last bits of the result: keep it
    let doubles = 2 * values.len();
    if doubles < 8 {
        // from minus zero, which keeps the sum of minus zeros one
        return values
            .iter()
            .fold(Complex64::new(-0.0, -0.0), |sum, value| sum + value);
    }
    if doubles <= BLOCK_DOUBLES {
        // four partial sums of the real and of the imaginary parts
        let mut partial = [Complex64::default(); 4];
        partial.copy_from_slice(&values[..4]);
        let whole = values.len() - values.len() % 4;
        for chunk in values[4..whole].as_chunks::<4>().0 {
            for (sum, value) in partial.iter_mut().zip(chunk) {
                *sum += value;
            }
        }
        let [a, b, c, d] = partial;
        return values[whole..]
            .iter()
            .fold((a + b) + (c + d), |sum, value| sum + value);
    }
    let mut half = doubles / 2;
    half -= half % 8;
    let (first, second) = values.split_at(half / 2);
    pairwise_sum(first) + pairwise_sum(second)
}
