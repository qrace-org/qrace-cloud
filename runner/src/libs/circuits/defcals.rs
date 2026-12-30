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

//! The frames a device lets pulse-level jobs play on, and its gates as the OpenPulse defcals it
//! publishes with its calibration, each playing what the gate plays

use std::collections::BTreeSet;

use indexmap::IndexMap;
use qrace_control::schedule::Complex64;
use serde_json::Value;

use crate::libs::circuits::device::{
    Coupler, Device, DeviceError, Qubit, get_ahead_qubits, get_device, get_element_name,
    get_frame_frequencies, to_whole,
};
use crate::libs::circuits::frame::{Frame, get_kind_name};
use crate::libs::circuits::waveforms::{
    SAMPLE_TIME, format_number, format_samples, get_drag_samples, get_soft_square_samples,
};
use crate::libs::config::device_parameters::{
    DeviceCalibration, GateDefcal, PulseFrame, RunnerConfig,
};

/// Adds to the calibration the frames the device's pulse-level jobs may play on and its gates'
/// defcals; none if its runner config sets no pulse limits, as it then takes no pulse-level jobs
pub fn add_pulse_calibration(
    calibration: DeviceCalibration,
    config: &RunnerConfig,
    hardware_config: Option<&Value>,
) -> Result<DeviceCalibration, DeviceError> {
    if config.pulse_limits.is_none() {
        return Ok(calibration);
    }
    let (frames, defcals) = get_pulse_calibration(config, hardware_config)?;
    Ok(DeviceCalibration {
        frames: Some(frames),
        defcals: Some(defcals),
        ..calibration
    })
}

/// The frames a device's pulse-level jobs may play on, and the defcals of its x, sx, rz and cz,
/// each playing what a job's gate of that name plays on qrace-control; none of either for a device
/// without a calibration
pub fn get_pulse_calibration(
    config: &RunnerConfig,
    hardware_config: Option<&Value>,
) -> Result<(Vec<PulseFrame>, Vec<GateDefcal>), DeviceError> {
    if config.calibration_config.is_none() {
        return Ok((Vec::new(), Vec::new()));
    }
    let frequencies = get_frame_frequencies(config)?;
    let qubit_numbers = config.device_config.qubit_numbers();
    let device = get_device(config)?;
    let ahead = get_ahead_qubits(&device, config, hardware_config);
    let frames = get_pulse_frames(&frequencies, &qubit_numbers)?;
    let defcals = get_gate_defcals(&device, &frequencies, &qubit_numbers, &ahead)?;
    Ok((frames, defcals))
}

/// The frames of the calibrated frequencies, whose qubits are the device's
fn get_pulse_frames(
    frequencies: &IndexMap<String, f64>,
    qubit_numbers: &[i64],
) -> Result<Vec<PulseFrame>, DeviceError> {
    let mut sorted: Vec<(&String, &f64)> = frequencies.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    let mut frames = Vec::new();
    for (name, &frequency) in sorted {
        let frame = Frame::from_name(name)
            .ok_or_else(|| DeviceError::Value(format!("{name} is not a frame's name")))?;
        let Some(qubits) = frame
            .qubit_ids
            .iter()
            .map(|id| find_index(qubit_numbers, *id))
            .collect()
        else {
            continue;
        };
        frames.push(PulseFrame {
            name: format_frame_name(&frame),
            kind: frame.kind,
            qubits,
            frequency,
        });
    }
    Ok(frames)
}

/// The place of the qubit among the device's
fn find_index(qubit_numbers: &[i64], id: i64) -> Option<i64> {
    qubit_numbers
        .iter()
        .position(|&number| number == id)
        .map(|index| index as i64)
}

/// The frame's name with its qubits' ids padded, as q06_drive
fn format_frame_name(frame: &Frame) -> String {
    let qubits: Vec<String> = frame
        .qubit_ids
        .iter()
        .map(|&id| get_element_name(id))
        .collect();
    format!("{}_{}", qubits.join("_"), get_kind_name(frame.kind))
}

/// The defcals of each driven qubit's x, sx and rz, and each coupler's cz
fn get_gate_defcals(
    device: &Device,
    frequencies: &IndexMap<String, f64>,
    qubit_numbers: &[i64],
    ahead: &BTreeSet<i64>,
) -> Result<Vec<GateDefcal>, DeviceError> {
    let mut defcals = Vec::new();
    for (index, &qubit_id) in qubit_numbers.iter().enumerate() {
        let frame = format!("{}_drive", get_element_name(qubit_id));
        let Some(qubit) = device.qubits.get(&qubit_id) else {
            continue;
        };
        if !qubit.is_driven() || !frequencies.contains_key(&frame) {
            continue;
        }
        defcals.extend(get_drive_defcals(qubit, index as i64, &frame)?);
    }
    for coupler in device.couplers.values() {
        let (Some(parent), Some(child)) = (
            find_index(qubit_numbers, coupler.parent),
            find_index(qubit_numbers, coupler.child),
        ) else {
            continue;
        };
        let flux = format!("{}_coupler", coupler.name);
        // it has no frame to play on, so its cz is its phase corrections alone
        let flux = frequencies.contains_key(&flux).then_some(flux);
        let body = write_cz_body(coupler, flux.as_deref(), ahead)?;
        defcals.push(get_defcal("cz", vec![parent, child], &body, ""));
        defcals.push(get_defcal("cz", vec![child, parent], &body, ""));
    }
    Ok(defcals)
}

/// The defcals of a driven qubit's x, sx and rz, on its drive frame
fn get_drive_defcals(
    qubit: &Qubit,
    index: i64,
    frame: &str,
) -> Result<Vec<GateDefcal>, DeviceError> {
    let pi_pulse = get_drag_samples(qubit)?;
    let mut defcals = Vec::new();
    for (gate, scale) in [("x", 1.0), ("sx", 0.5)] {
        let scaled: Vec<Complex64> = pi_pulse
            .iter()
            // as Python multiplies a float by a complex number, a complex one of no
            // imaginary part
            .map(|s| Complex64::new(scale, 0.0) * s)
            .collect();
        let samples = format_samples(&scaled);
        let body = format!("waveform {gate}_pulse = {samples};\nplay({frame}, {gate}_pulse);");
        defcals.push(get_defcal(gate, vec![index], &body, ""));
    }
    defcals.push(get_defcal(
        "rz",
        vec![index],
        &format!("shift_phase({frame}, theta);"),
        "angle theta",
    ));
    Ok(defcals)
}

/// The defcal of the gate on the physical qubits, with the body's statements
fn get_defcal(gate: &str, qubits: Vec<i64>, body: &str, parameter: &str) -> GateDefcal {
    let signature = if parameter.is_empty() {
        gate.to_owned()
    } else {
        format!("{gate}({parameter})")
    };
    let operands: Vec<String> = qubits.iter().map(|qubit| format!("${qubit}")).collect();
    let statements: String = body.lines().map(|line| format!("    {line}\n")).collect();
    let program = format!(
        "defcal {signature} {} {{\n{statements}}}",
        operands.join(", ")
    );
    GateDefcal {
        gate: gate.to_owned(),
        qubits,
        program,
    }
}

/// The statements of a coupler's cz: its flux pulse between its waits, and then its qubits'
/// phase corrections, negated on a carrier they move ahead; the corrections alone where its flux
/// has no frame
fn write_cz_body(
    coupler: &Coupler,
    flux: Option<&str>,
    ahead: &BTreeSet<i64>,
) -> Result<String, DeviceError> {
    let mut lines = Vec::new();
    if let Some(flux) = flux
        && coupler.duration > 0.0
    {
        lines = write_flux_lines(coupler, flux)?;
    }
    let drives = [coupler.parent, coupler.child]
        .map(|qubit_id| format!("{}_drive", get_element_name(qubit_id)));
    if let Some(flux) = flux {
        lines.push(format!("barrier {flux}, {};", drives.join(", ")));
    }
    for (qubit_id, drive, phase) in [
        (coupler.parent, &drives[0], coupler.parent_phase),
        (coupler.child, &drives[1], coupler.child_phase),
    ] {
        let sign = if ahead.contains(&qubit_id) { -1.0 } else { 1.0 };
        lines.push(format!(
            "shift_phase({drive}, {});",
            format_number(Complex64::new(sign * phase, 0.0))
        ));
    }
    Ok(lines.join("\n"))
}

/// The statements that play a coupler's flux pulse, its wait before and after
fn write_flux_lines(coupler: &Coupler, flux: &str) -> Result<Vec<String>, DeviceError> {
    let samples = to_whole(coupler.wait / SAMPLE_TIME)?;
    let wait = (samples > 0.0).then(|| format!("delay[{}dt] {flux};", samples as i64));
    let soft_square: Vec<Complex64> = get_soft_square_samples(coupler)?
        .into_iter()
        .map(|sample| Complex64::new(sample, 0.0))
        .collect();
    let mut lines = vec![format!(
        "waveform square = {};",
        format_samples(&soft_square)
    )];
    lines.extend(wait.clone());
    lines.push(format!("play({flux}, square);"));
    lines.extend(wait);
    Ok(lines)
}
