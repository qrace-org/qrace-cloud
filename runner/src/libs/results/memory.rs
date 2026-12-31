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

//! A job's memory: each shot's classical register as hex, or its IQ points

use std::collections::BTreeMap;

use indexmap::IndexMap;
use num_complex::Complex64;
use serde::Serialize;

use crate::libs::circuits::CircuitReadout;
use crate::libs::config::device_parameters::DeviceCalibration;
use crate::libs::results::job::{Acquisitions, Dataset, QuantumJob};
use crate::libs::results::lda::apply_linear_discriminator;
use crate::libs::results::{MeasLevel, ResultsError, invalid};

/// The memory of a job's experiments: per experiment, each shot's register as hex; or per
/// experiment and shot, each measured bit's `[I, Q]`; or per experiment and measured bit, the
/// `[I, Q]` of each nanosecond
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Memory {
    Hex(Vec<Vec<String>>),
    Iq(Vec<Vec<Vec<[f64; 2]>>>),
}

/// What a job's result needs of one of its circuits
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JobResultCircuit {
    pub name: String,
    pub num_clbits: u64,
}

/// A job's result: its memory and how it ran, in the order the job's JSON keeps them
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JobResult {
    pub memory: Memory,
    pub shots: u64,
    pub meas_level: i64,
    /// `avg` or `single`
    pub meas_return: &'static str,
    pub circuits: Vec<JobResultCircuit>,
}

/// The job's result, its memory discriminated with the calibration where its meas_level is 2
pub fn get_job_result(
    job: &QuantumJob,
    calibration: Option<&DeviceCalibration>,
) -> Result<JobResult, ResultsError> {
    let memory = get_memory(job, calibration)?;
    Ok(JobResult {
        memory,
        shots: job.shots,
        meas_level: job.meas_level.into(),
        meas_return: job.meas_return.get_name(),
        circuits: list_circuits(job),
    })
}

/// Each experiment's hex of each shot's register: each measurement's states, as the
/// discriminator gives them from the number in a qubit's id and its IQ points, go to the
/// classical bit its readout names, a later measurement of a bit replacing an earlier one;
/// bit 0 is the least significant
// the discriminator is an argument, so that one other than the calibration's can be given;
// `FnMut` as it may keep state between qubits
pub fn discriminate_circuit_results(
    job: &QuantumJob,
    mut discriminator: impl FnMut(i64, &[Complex64]) -> Result<Vec<u8>, ResultsError>,
) -> Result<Vec<Vec<String>>, ResultsError> {
    let mut memory = Vec::new();
    for (readout, dataset) in pair_with_readouts(job)? {
        let states_by_clbit = discriminate_experiment(readout, dataset, &mut discriminator)?;
        let shots = count_shots(dataset);
        memory.push(to_hex_shots(&states_by_clbit, readout.num_clbits, shots)?);
    }
    Ok(memory)
}

/// Each experiment's IQ points, per shot, per measured classical bit in order, each from the
/// bit's last measurement
pub fn get_circuit_iq_memory(job: &QuantumJob) -> Result<Vec<Vec<Vec<[f64; 2]>>>, ResultsError> {
    let mut memory = Vec::new();
    for (readout, dataset) in pair_with_readouts(job)? {
        let channels = order_channels_by_clbit(readout, dataset)?;
        let mut shots = Vec::new();
        for shot in 0..count_shots(dataset) {
            shots.push(get_shot_iq_points(&channels, shot)?);
        }
        memory.push(shots);
    }
    Ok(memory)
}

/// Each experiment's traces, per measured classical bit in order, each of the bit's last
/// measurement
fn get_circuit_traces(job: &QuantumJob) -> Result<Vec<Vec<Vec<[f64; 2]>>>, ResultsError> {
    let mut memory = Vec::new();
    for (readout, dataset) in pair_with_readouts(job)? {
        let mut traces = Vec::new();
        for acquisitions in order_channels_by_clbit(readout, dataset)? {
            let values = acquisitions.get_values().iter();
            traces.push(values.map(|value| to_iq_point(*value)).collect());
        }
        memory.push(traces);
    }
    Ok(memory)
}

/// The memory of the job's meas_level: hex registers, IQ points or traces
fn get_memory(
    job: &QuantumJob,
    calibration: Option<&DeviceCalibration>,
) -> Result<Memory, ResultsError> {
    match job.meas_level {
        MeasLevel::Discriminated => {
            let calibration =
                calibration.ok_or_else(|| invalid("there is no calibration to discriminate by"))?;
            let registers = discriminate_circuit_results(job, |qubit_id, points| {
                apply_linear_discriminator(calibration, qubit_id, points)
            })?;
            Ok(Memory::Hex(registers))
        }
        MeasLevel::Integrated => Ok(Memory::Iq(get_circuit_iq_memory(job)?)),
        MeasLevel::Raw => Ok(Memory::Iq(get_circuit_traces(job)?)),
    }
}

/// The name and number of bits of each of the job's circuits
fn list_circuits(job: &QuantumJob) -> Vec<JobResultCircuit> {
    job.readouts
        .iter()
        .map(|readout| JobResultCircuit {
            name: readout.name.clone(),
            num_clbits: readout.num_clbits,
        })
        .collect()
}

/// Each readout with its experiment's results
// `impl Iterator` with `&`: the pairs are borrowed from the job as they are read.
fn pair_with_readouts(
    job: &QuantumJob,
) -> Result<impl Iterator<Item = (&CircuitReadout, &Dataset)>, ResultsError> {
    if job.readouts.len() != job.results.len() {
        return Err(invalid(format!(
            "the job has {} readouts for {} experiment results",
            job.readouts.len(),
            job.results.len()
        )));
    }
    Ok(job.readouts.iter().zip(job.results.values()))
}

/// The state of each shot of each classical bit an experiment measures
fn discriminate_experiment(
    readout: &CircuitReadout,
    dataset: &Dataset,
    discriminator: &mut impl FnMut(i64, &[Complex64]) -> Result<Vec<u8>, ResultsError>,
) -> Result<IndexMap<u64, Vec<u8>>, ResultsError> {
    let mut states_by_clbit = IndexMap::new();
    for (channel, measurement) in readout.measurements.iter().enumerate() {
        let points = get_shots(get_channel(dataset, channel)?)?;
        let states = discriminator(measurement.qubit_id, points)?;
        states_by_clbit.insert(measurement.clbit, states);
    }
    Ok(states_by_clbit)
}

/// The number of shots, one where they are averaged
fn count_shots(dataset: &Dataset) -> usize {
    for acquisitions in dataset.values() {
        if let Acquisitions::PerShot(points) = acquisitions {
            return points.len();
        }
    }
    1
}

/// The IQ point of each shot
fn get_shots(acquisitions: &Acquisitions) -> Result<&[Complex64], ResultsError> {
    match acquisitions {
        Acquisitions::PerShot(points) => Ok(points),
        Acquisitions::Averaged(_) | Acquisitions::Trace { .. } => {
            Err(invalid("the shots of the job are averaged"))
        }
    }
}

/// The acquisitions of each measured classical bit, in the bits' order, those of the bit's
/// last measurement
// `'d`: the acquisitions are borrowed from the dataset rather than copied
fn order_channels_by_clbit<'d>(
    readout: &CircuitReadout,
    dataset: &'d Dataset,
) -> Result<Vec<&'d Acquisitions>, ResultsError> {
    let mut channels_by_clbit = BTreeMap::new();
    for (channel, measurement) in readout.measurements.iter().enumerate() {
        channels_by_clbit.insert(measurement.clbit, channel);
    }
    let mut channels = Vec::new();
    for channel in channels_by_clbit.into_values() {
        channels.push(get_channel(dataset, channel)?);
    }
    Ok(channels)
}

/// The acquisitions of a channel of an experiment
fn get_channel(dataset: &Dataset, channel: usize) -> Result<&Acquisitions, ResultsError> {
    let found = match u32::try_from(channel) {
        Ok(number) => dataset.get(&number),
        Err(_) => None,
    };
    found.ok_or_else(|| invalid(format!("'{channel}'")))
}

/// The IQ point of each channel in the shot, or its mean over the shots where only that was
/// kept, (0, 0) for one that is not finite
fn get_shot_iq_points(
    channels: &[&Acquisitions],
    shot: usize,
) -> Result<Vec<[f64; 2]>, ResultsError> {
    let mut points = Vec::with_capacity(channels.len());
    for acquisitions in channels {
        let point = match acquisitions {
            Acquisitions::PerShot(points) => points.get(shot),
            Acquisitions::Averaged(point) => Some(point),
            Acquisitions::Trace { .. } => None,
        };
        let point = point.ok_or_else(|| invalid(format!("a channel has no shot {shot}")))?;
        points.push(to_iq_point(*point));
    }
    Ok(points)
}

/// The point as `[I, Q]`, `[0, 0]` for one that is not finite
fn to_iq_point(value: Complex64) -> [f64; 2] {
    if value.re.is_finite() && value.im.is_finite() {
        [value.re, value.im]
    } else {
        [0.0, 0.0]
    }
}

/// The hex of each shot's register, as Python's `hex` writes it. A bit no qubit is measured
/// into is 0
fn to_hex_shots(
    states_by_clbit: &IndexMap<u64, Vec<u8>>,
    num_clbits: u64,
    shots: usize,
) -> Result<Vec<String>, ResultsError> {
    let width = usize::try_from(num_clbits).map_err(|error| invalid(error.to_string()))?;
    // of four bits each, the least significant first
    let mut registers = vec![vec![0u8; width.div_ceil(4)]; shots];
    for (&clbit, states) in states_by_clbit {
        check_clbit(clbit, num_clbits)?;
        check_state_count(states.len(), shots)?;
        set_clbit(&mut registers, clbit, states);
    }
    Ok(registers.iter().map(|nibbles| write_hex(nibbles)).collect())
}

/// Checks that the register has the bit
fn check_clbit(clbit: u64, num_clbits: u64) -> Result<(), ResultsError> {
    if clbit >= num_clbits {
        return Err(invalid(format!(
            "index {clbit} is out of bounds for axis 0 with size {num_clbits}"
        )));
    }
    Ok(())
}

/// Checks that there is one state for all shots, or one per shot
fn check_state_count(count: usize, shots: usize) -> Result<(), ResultsError> {
    if count != shots && count != 1 {
        return Err(invalid(format!(
            "could not broadcast input array from shape ({count},) into shape ({shots},)"
        )));
    }
    Ok(())
}

/// Sets the bit in the register of each shot whose state is not 0
fn set_clbit(registers: &mut [Vec<u8>], clbit: u64, states: &[u8]) {
    let (nibble, bit) = ((clbit / 4) as usize, clbit % 4);
    for (shot, nibbles) in registers.iter_mut().enumerate() {
        let state = states[if states.len() == 1 { 0 } else { shot }];
        if state != 0 {
            nibbles[nibble] |= 1 << bit;
        }
    }
}

/// The hex of a register given as nibbles, the least significant first
fn write_hex(nibbles: &[u8]) -> String {
    let Some(last) = nibbles.iter().rposition(|&nibble| nibble != 0) else {
        return String::from("0x0");
    };
    let mut text = String::from("0x");
    for &nibble in nibbles[..=last].iter().rev() {
        text.push(char::from_digit(u32::from(nibble), 16).unwrap_or('0'));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_holds_each_bits_states_and_zero_elsewhere() {
        let states = IndexMap::from([(0, vec![1, 0, 1]), (2, vec![1])]);

        let shots = to_hex_shots(&states, 3, 3).unwrap();

        assert_eq!(shots, ["0x5", "0x4", "0x5"]);
    }

    #[test]
    fn each_shot_reads_as_hex_least_significant_bit_first() {
        let states = IndexMap::from([(0, vec![1, 0]), (2, vec![0, 1])]);

        assert_eq!(to_hex_shots(&states, 3, 2).unwrap(), ["0x1", "0x4"]);
    }

    #[test]
    fn a_register_wider_than_64_bits_is_whole() {
        let states = IndexMap::from([(0, vec![1]), (63, vec![1]), (64, vec![1])]);

        let shots = to_hex_shots(&states, 65, 1).unwrap();

        assert_eq!(shots, ["0x18000000000000001"]);
    }
}
