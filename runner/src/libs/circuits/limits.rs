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

//! Checks that a job's pulse-level blocks keep to the limits the device's operators set, as the
//! device is open to whoever the cloud lets send to it

use indexmap::IndexMap;

use crate::libs::circuits::device::{get_element_name, parse_qubit_name};
use crate::libs::circuits::frame::{Frame, get_kind_name};
use crate::libs::circuits::pulses::{PulseOperation, PulseUse};
use crate::libs::circuits::refusal::CircuitError;
use crate::libs::config::ConfigError;
use crate::libs::config::device_parameters::{
    DeviceCalibration, FrameKind, PulseLimits, RunnerConfig,
};

/// Checks the pulse-level blocks of a job's circuits keep to the device's limits; a job of none
/// is not checked
///
/// Each play is checked for its kind of frame, its amplitude and its samples, each change of a
/// frame's frequency for how far it moves the frame from its calibrated frequency, and each
/// capture for its duration; each frame's energy per shot and over the job, and the duration of a
/// circuit's blocks per shot, for theirs. Each circuit's pulses come with the times that the job
/// plays them.
// `'a`: the circuits' pulses are borrowed, and `impl IntoIterator` takes them from any
// collection or iterator
pub fn check_pulse_limits<'a>(
    circuits: impl IntoIterator<Item = (Option<&'a PulseUse>, u64)>,
    limits: Option<&PulseLimits>,
    frame_frequencies: &IndexMap<String, f64>,
) -> Result<(), CircuitError> {
    let pulse_uses: Vec<(&PulseUse, u64)> = circuits
        .into_iter()
        .filter_map(|(pulses, times)| Some((pulses?, times)))
        .collect();
    if pulse_uses.is_empty() {
        return Ok(());
    }
    let limits = limits.ok_or_else(|| {
        CircuitError::unsupported(
            "the device takes no pulse-level jobs: its operators have set no pulse limits",
        )
    })?;

    let mut job_energies: IndexMap<String, f64> = IndexMap::new();
    for (pulses, times) in pulse_uses {
        for (frame, energy) in check_circuit_pulses(pulses, limits, frame_frequencies)? {
            *job_energies.entry(frame).or_insert(0.0) += energy * times as f64;
        }
    }
    check_energies(&job_energies, &limits.max_energy_per_job, "over the job")
}

/// The calibrated frequency of each frame the device publishes: each qubit's drive and readout,
/// and each coupler's flux at its CZ's; a frame of no calibrated frequency is left out
pub fn get_calibrated_frame_frequencies(
    config: &RunnerConfig,
) -> Result<IndexMap<String, f64>, ConfigError> {
    let mut frequencies = IndexMap::new();
    if config.calibration_config.is_none() {
        return Ok(frequencies);
    }
    let calibration = DeviceCalibration::from_config(config)?;
    for qubit in &calibration.qubits {
        if let (Some(id), Some(frequency)) = (qubit.id, &qubit.frequency) {
            frequencies.insert(format!("q{id:02}_drive"), frequency.value);
        }
    }
    for resonator in calibration.resonators.iter().flatten() {
        if let (Some(id), Some(frequency)) = (resonator.id, &resonator.frequency) {
            frequencies.insert(format!("q{id:02}_readout"), frequency.value);
        }
    }
    for coupler in calibration.couplers.iter().flatten() {
        let (Some(frequency), Some(full_name)) = (&coupler.frequency, &coupler.full_name) else {
            continue;
        };
        if full_name.is_empty() {
            continue;
        }
        let name = format_coupler_frame_name(full_name)?;
        frequencies.insert(name, frequency.value);
    }
    Ok(frequencies)
}

/// Checks a circuit's pulses keep to the limits, and gets each frame's energy in a shot
fn check_circuit_pulses(
    pulses: &PulseUse,
    limits: &PulseLimits,
    frame_frequencies: &IndexMap<String, f64>,
) -> Result<IndexMap<String, f64>, CircuitError> {
    let mut energies: IndexMap<String, f64> = IndexMap::new();
    for op in &pulses.operations {
        let frame = op.frame();
        let calibrated = *frame_frequencies.get(frame).ok_or_else(|| {
            CircuitError::unsupported(format!("frame {frame} is not one of the device's"))
        })?;
        check_operation(op, calibrated, limits)?;
        if let PulseOperation::Play { energy, .. } = op {
            *energies.entry(frame.to_owned()).or_insert(0.0) += energy;
        }
    }
    check_at_most(
        || "the pulse-level blocks of a shot".to_owned(),
        pulses.duration,
        limits.max_pulse_duration,
        Some((1e-6, "us")),
    )?;
    check_energies(&energies, &limits.max_energy_per_shot, "in a shot")?;
    Ok(energies)
}

/// Checks one use of a frame, calibrated at the frequency, keeps to the limits
fn check_operation(
    op: &PulseOperation,
    calibrated: f64,
    limits: &PulseLimits,
) -> Result<(), CircuitError> {
    let frame = op.frame();
    match op {
        PulseOperation::Play {
            num_samples, peak, ..
        } => check_play(frame, *num_samples, *peak, limits),
        PulseOperation::FrequencySetting { frequency, .. } => check_at_most(
            || format!("moving {frame} from its calibrated frequency"),
            (frequency - calibrated).abs(),
            limits.max_frequency_offset,
            Some((1e6, "MHz")),
        ),
        PulseOperation::Capture { duration, .. } => check_at_most(
            || format!("a capture on {frame}"),
            *duration,
            limits.max_capture_duration,
            Some((1e-6, "us")),
        ),
        PulseOperation::FrameUse { .. } => Ok(()),
    }
}

/// Checks a waveform played on the frame for its amplitude and its samples
fn check_play(
    frame: &str,
    num_samples: u64,
    peak: f64,
    limits: &PulseLimits,
) -> Result<(), CircuitError> {
    check_at_most(
        || format!("the amplitude of a waveform on {frame}"),
        peak,
        get_kind_limit(&limits.max_amplitude, frame)?,
        None,
    )?;
    check_at_most(
        || format!("the samples of a waveform on {frame}"),
        num_samples as f64,
        limits.max_samples_per_waveform as f64,
        None,
    )
}

/// Checks each frame's energy is within the limit of its kind, over the `span` of time named
fn check_energies(
    energies: &IndexMap<String, f64>,
    limits: &IndexMap<FrameKind, f64>,
    span: &str,
) -> Result<(), CircuitError> {
    for (frame, energy) in energies {
        let limit = get_kind_limit(limits, frame)?;
        check_at_most(
            || format!("the energy on {frame} {span}"),
            *energy,
            limit,
            None,
        )?;
    }
    Ok(())
}

/// The limit of the frame's kind
fn get_kind_limit(limits: &IndexMap<FrameKind, f64>, frame: &str) -> Result<f64, CircuitError> {
    let kind = Frame::from_name(frame)
        .ok_or_else(|| CircuitError::Internal(format!("{frame} is not a frame's name")))?
        .kind;
    limits.get(&kind).copied().ok_or_else(|| {
        let name = get_kind_name(kind);
        CircuitError::unsupported(format!("{name} frames may not be played on this device"))
    })
}

/// Checks the value of what is described is at most the limit, both shown in the unit of the
/// given size and name
// `what` is a closure, so that the description is written only for a value that is refused
fn check_at_most(
    what: impl FnOnce() -> String,
    value: f64,
    limit: f64,
    unit: Option<(f64, &str)>,
) -> Result<(), CircuitError> {
    if value > limit * (1.0 + 1e-9) {
        let (size, name) = unit.unwrap_or((1.0, ""));
        let message = format!(
            "{}, {} {name}, is beyond the device's limit of {} {name}",
            what(),
            format_general(value / size),
            format_general(limit / size),
        )
        .replace(" ,", ",");
        return Err(CircuitError::unsupported(message.trim_end()));
    }
    Ok(())
}

/// A number as Python's `.6g` formats it
fn format_general(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if !(-4..6).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim_zeros(mantissa), exponent.abs())
    } else {
        trim_zeros(&format!("{value:.*}", (5 - exponent) as usize))
    }
}

/// The number without the zeros, or the point, that end its fraction
fn trim_zeros(text: &str) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text.to_owned()
    }
}

/// The name of the flux frame of a coupler named after its qubits, their numbers padded
fn format_coupler_frame_name(full_name: &str) -> Result<String, ConfigError> {
    let mut qubits = Vec::new();
    for qubit in full_name.split('_') {
        let Some(id) = parse_qubit_name(qubit) else {
            return Err(ConfigError::Refused(format!(
                "invalid literal for int() with base 10: '{}'",
                qubit.trim_start_matches('q')
            )));
        };
        qubits.push(get_element_name(id));
    }
    Ok(format!("{}_coupler", qubits.join("_")))
}

#[cfg(test)]
mod tests {
    use super::format_general;

    #[test]
    fn numbers_are_written_as_pythons_g_format_writes_them() {
        let cases = [
            (0.6, "0.6"),
            (1100.0, "1100"),
            (1.08e-6, "1.08e-06"),
            (2.56e-7, "2.56e-07"),
            (20.0, "20"),
            (1e6, "1e+06"),
            (999999.5, "1e+06"),
            (0.0001, "0.0001"),
            (123456.0, "123456"),
            (-1.5, "-1.5"),
        ];
        for (value, expected) in cases {
            assert_eq!(format_general(value), expected);
        }
    }
}
