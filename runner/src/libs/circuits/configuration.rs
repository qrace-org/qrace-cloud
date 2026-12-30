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

//! The qrace-control device configurations of a device: that of its calibration, by which a circuit
//! is compiled, and that by which a circuit is read, which no calibration changes

use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use indexmap::IndexMap;
use qrace_control::schedule::{Complex64, QuantumDevice};
use serde_json::Value;

use crate::libs::circuits::device::{
    Coupler, Device, DeviceError, Qubit, RELAXATION_DURATION, RESET_DURATION, TIMEGRID,
    get_ahead_qubits, get_device, get_element_name, get_frame_frequencies,
};
use crate::libs::circuits::document::{Doc, object};
use crate::libs::circuits::frame::Frame;
use crate::libs::circuits::waveforms::{get_drag_samples, get_soft_square_samples};
use crate::libs::config::device_parameters::{FrameKind, RunnerConfig};

/// The samples of a pulse that stands in for a calibrated one
const STAND_IN_SAMPLES: [f64; 4] = [0.5, 0.5, 0.5, 0.5];
/// how many reading configurations are kept, as the Python backend keeps
const CACHE_SIZE: usize = 16;

/// The reading configurations made, the last used at the end
// `Mutex`: one cache for every thread; `Arc`: a configuration stays in use after the cache
// has dropped it
type Cache = Mutex<Vec<(ReadingKey, Arc<QuantumDevice>)>>;

/// Why a device configuration cannot be made
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error(transparent)]
    Device(#[from] DeviceError),
    #[error(transparent)]
    QraceControl(#[from] qrace_control::Error),
}

/// What a reading configuration is made of
#[derive(Debug, Clone, PartialEq, Eq)]
struct ReadingKey {
    qubit_ids: Vec<i64>,
    couplings: Vec<(i64, i64)>,
    /// each frame's name, port and frequency's bits
    frames: Vec<(String, String, u64)>,
}

/// qrace-control's device configuration of a device's calibration: each transmon's and coupler's
/// pulses, the frames the device publishes and the rules a program is converted by, as late as
/// possible
///
/// A transmon or coupler the calibration says too little of is left without the pulses it lacks,
/// so that qrace-control refuses a circuit that needs them.
pub fn get_device_config(
    config: &RunnerConfig,
    hardware_config: Option<&Value>,
) -> Result<QuantumDevice, BuildError> {
    let device = get_device(config)?;
    let ahead = get_ahead_qubits(&device, config, hardware_config);
    let qubit_ids = config.device_config.qubit_numbers();
    let elements = get_elements(&device, &qubit_ids, &ahead)?;
    let document = object! {
        "name" => config.general_config.name.as_str(),
        "scheduling_strategy" => "alap",
        "elements" => Doc::Map(elements),
        "edges" => get_edges(&device, &qubit_ids)?,
        "program_rules" => get_program_rules(config, &qubit_ids, &ahead)?,
    };
    Ok(QuantumDevice::from_json(&document.to_json_text())?)
}

/// The device configuration by which a circuit is read: every transmon and coupler with a
/// stand-in pulse, on ports apart from the frames', and no grid that would round what a circuit
/// writes
///
/// `frames` are each frame a circuit may play on, as its name, its port and its frequency in
/// hertz; a frame's clock is named after its port. The configurations of the last few devices are
/// kept.
pub fn get_reading_config(
    qubit_ids: &[i64],
    couplings: &[(i64, i64)],
    frames: &[(String, String, f64)],
) -> Result<Arc<QuantumDevice>, qrace_control::Error> {
    // made on first use, then kept for as long as the process runs
    static CACHE: LazyLock<Cache> = LazyLock::new(|| Mutex::new(Vec::new()));
    let key = get_reading_key(qubit_ids, couplings, frames);
    if let Some(device) = take_cached(&CACHE, &key) {
        return Ok(device);
    }
    // built without holding the lock, so that others need not wait for it
    let device = Arc::new(new_reading_config(qubit_ids, couplings, frames)?);
    keep_cached(&CACHE, key, device.clone());
    Ok(device)
}

/// Each of the qubits' transmons, those without a calibration left without pulses
fn get_elements(
    device: &Device,
    qubit_ids: &[i64],
    ahead: &BTreeSet<i64>,
) -> Result<Vec<(String, Doc)>, DeviceError> {
    let mut elements = Vec::new();
    for &qubit_id in qubit_ids {
        let name = get_element_name(qubit_id);
        let empty = Qubit {
            name: name.clone(),
            ..Qubit::default()
        };
        let qubit = device.qubits.get(&qubit_id).unwrap_or(&empty);
        elements.push((name, get_element(qubit, ahead.contains(&qubit_id))?));
    }
    Ok(elements)
}

/// The transmon's element of the device configuration
fn get_element(qubit: &Qubit, is_ahead: bool) -> Result<Doc, DeviceError> {
    let mut entries = vec![
        ("element_type".to_owned(), Doc::from("BasicTransmonElement")),
        ("name".to_owned(), qubit.name.as_str().into()),
        ("reset".to_owned(), object! { "duration" => RESET_DURATION }),
        (
            "rz".to_owned(),
            object! {
                "phase_direction" => if is_ahead { "ahead" } else { "behind" },
                "duration" => TIMEGRID,
            },
        ),
    ];
    let mut clock_freqs = Vec::new();
    if qubit.is_driven() {
        let rxy = object! { "samples" => write_samples(get_drag_samples(qubit)?) };
        entries.push(("rxy".to_owned(), rxy));
        clock_freqs.push(("f01".to_owned(), to_number(qubit.frequency)));
    }
    if qubit.is_read() {
        entries.push(("measure".to_owned(), get_measure(qubit)));
        clock_freqs.push(("readout".to_owned(), to_number(qubit.readout_frequency)));
    }
    // after `rz`, before the pulses
    entries.insert(4, ("clock_freqs".to_owned(), Doc::Map(clock_freqs)));
    Ok(Doc::Map(entries))
}

/// Samples as the device configuration writes them: a number, or a [real, imaginary] pair
fn write_samples(samples: Vec<Complex64>) -> Doc {
    Doc::List(
        samples
            .into_iter()
            .map(|sample| {
                if sample.im == 0.0 {
                    sample.re.into()
                } else {
                    Doc::List(vec![sample.re.into(), sample.im.into()])
                }
            })
            .collect(),
    )
}

/// A calibrated number, which `is_driven` and `is_read` have found there
fn to_number(value: Option<f64>) -> Doc {
    Doc::Float(value.unwrap_or(f64::NAN))
}

/// The pulse and acquisition by which a transmon is measured
fn get_measure(qubit: &Qubit) -> Doc {
    object! {
        "pulse_amp" => to_number(qubit.readout_amplitude),
        "pulse_duration" => to_number(qubit.readout_duration),
        "acq_delay" => qubit.acq_delay,
        "integration_time" => to_number(qubit.integration_time),
        "reset_clock_phase" => false,
    }
}

/// The edge of each coupler between two of the qubits
fn get_edges(device: &Device, qubit_ids: &[i64]) -> Result<Doc, DeviceError> {
    let mut edges: IndexMap<String, Doc> = IndexMap::new();
    for coupler in device.couplers.values() {
        if qubit_ids.contains(&coupler.parent) && qubit_ids.contains(&coupler.child) {
            edges.insert(coupler.name.clone(), get_edge(coupler)?);
        }
    }
    Ok(Doc::Map(edges.into_iter().collect()))
}

/// The coupler's edge of the device configuration
fn get_edge(coupler: &Coupler) -> Result<Doc, DeviceError> {
    let flux_pulse = get_flux_pulse(coupler)?;
    Ok(object! {
        "edge_type" => "CompositeSquareEdge",
        "parent_element_name" => get_element_name(coupler.parent),
        "child_element_name" => get_element_name(coupler.child),
        "cz" => object! {
            "parent_phase_correction" => coupler.parent_phase.to_degrees(),
            "child_phase_correction" => coupler.child_phase.to_degrees(),
            "flux_pulse" => flux_pulse,
        },
    })
}

/// The pulse of a coupler's CZ, without samples if the calibration says too little of it
fn get_flux_pulse(coupler: &Coupler) -> Result<Doc, DeviceError> {
    let mut flux_pulse = vec![
        ("wait_time".to_owned(), Doc::Float(coupler.wait)),
        ("port".to_owned(), format!("{}:fl", coupler.name).into()),
        ("clock".to_owned(), format!("{}.cz", coupler.name).into()),
    ];
    if coupler.duration > 0.0 && coupler.frequency != 0.0 {
        let samples = get_soft_square_samples(coupler)?
            .into_iter()
            .map(|sample| Complex64::new(sample, 0.0))
            .collect();
        flux_pulse.push(("samples".to_owned(), write_samples(samples)));
    }
    Ok(Doc::Map(flux_pulse))
}

/// The rules by which qrace-control converts a program for the device
fn get_program_rules(
    config: &RunnerConfig,
    qubit_ids: &[i64],
    ahead: &BTreeSet<i64>,
) -> Result<Doc, DeviceError> {
    Ok(object! {
        "qubits" => list_element_names(qubit_ids),
        "shot_start_delay" => RELAXATION_DURATION,
        "shot_end_delay" => TIMEGRID,
        "frame_grid" => TIMEGRID,
        "capture_holds_frame" => true,
        "scalar_index" => true,
        "delay_grid" => TIMEGRID,
        "gates" => "cz_and_rotations",
        "measurements" => "runs",
        "acquisitions" => "numbered",
        "waveforms" => "openpulse",
        "frames" => get_frames(config, ahead)?,
        "frame_update_duration" => TIMEGRID,
        "capture_grid" => TIMEGRID,
    })
}

/// The names of the qubits' elements, as values of a document
fn list_element_names(qubit_ids: &[i64]) -> Vec<Doc> {
    qubit_ids
        .iter()
        .map(|&id| get_element_name(id).into())
        .collect()
}

/// Each published frame of the device's qubits, with its port and clock
fn get_frames(config: &RunnerConfig, ahead: &BTreeSet<i64>) -> Result<Doc, DeviceError> {
    let qubit_ids = config.device_config.qubit_numbers();
    let mut frames = Vec::new();
    for (name, frequency) in get_frame_frequencies(config)? {
        let frame = Frame::from_name(&name)
            .ok_or_else(|| DeviceError::Value(format!("{name} is not a frame's name")))?;
        if !frame.qubit_ids.iter().all(|id| qubit_ids.contains(id)) {
            continue;
        }
        let elements: Vec<String> = frame
            .qubit_ids
            .iter()
            .map(|&id| get_element_name(id))
            .collect();
        let (port, clock) = get_frame_wiring(frame.kind, &elements);
        let negates_phase = frame.kind == FrameKind::Drive && ahead.contains(&frame.qubit_ids[0]);
        frames.push((
            name,
            object! {
                "port" => port,
                "clock" => clock,
                "frequency" => frequency,
                "elements" => elements.into_iter().map(Doc::from).collect::<Vec<Doc>>(),
                "negates_phase" => negates_phase,
            },
        ));
    }
    Ok(Doc::Map(frames))
}

/// The port and clock of a frame of the kind on the elements
fn get_frame_wiring(kind: FrameKind, elements: &[String]) -> (String, String) {
    match kind {
        FrameKind::Drive => (format!("{}:mw", elements[0]), format!("{}.01", elements[0])),
        FrameKind::Readout => (
            format!("{}:res", elements[0]),
            format!("{}.ro", elements[0]),
        ),
        FrameKind::Coupler => {
            let coupler = elements.join("_");
            (format!("{coupler}:fl"), format!("{coupler}.cz"))
        }
    }
}

/// The key a reading configuration is kept by
fn get_reading_key(
    qubit_ids: &[i64],
    couplings: &[(i64, i64)],
    frames: &[(String, String, f64)],
) -> ReadingKey {
    ReadingKey {
        qubit_ids: qubit_ids.to_vec(),
        couplings: couplings.to_vec(),
        // a frequency's bits can be compared for equality, as a float cannot be
        frames: frames
            .iter()
            .map(|(name, port, frequency)| (name.clone(), port.clone(), frequency.to_bits()))
            .collect(),
    }
}

/// The configuration kept for the key, moved to the end as the last used
fn take_cached(cache: &Cache, key: &ReadingKey) -> Option<Arc<QuantumDevice>> {
    let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
    let index = cache.iter().position(|(other, _)| other == key)?;
    let entry = cache.remove(index);
    let device = entry.1.clone();
    cache.push(entry);
    Some(device)
}

/// A reading configuration of the qubits, couplings and frames
fn new_reading_config(
    qubit_ids: &[i64],
    couplings: &[(i64, i64)],
    frames: &[(String, String, f64)],
) -> Result<QuantumDevice, qrace_control::Error> {
    let element_names: Vec<String> = qubit_ids.iter().map(|&id| get_element_name(id)).collect();
    let edge_map = get_stand_in_edges(couplings);
    let frame_map = get_reading_frames(frames, &element_names);
    let stand_ins = element_names
        .iter()
        .map(|name| (name.clone(), get_stand_in_element(name)))
        .collect();
    let document = object! {
        "name" => "reading",
        "scheduling_strategy" => "alap",
        "elements" => Doc::Map(stand_ins),
        "edges" => Doc::Map(edge_map.into_iter().collect()),
        "program_rules" => object! {
            "qubits" => element_names.iter().map(|name| name.as_str().into()).collect::<Vec<Doc>>(),
            // so that a circuit of no operations is still a schedule
            "shot_start_delay" => TIMEGRID,
            "gates" => "cz_and_rotations",
            "measurements" => "runs",
            "acquisitions" => "numbered",
            "waveforms" => "openpulse",
            "capture_holds_frame" => true,
            // so that q[0] of `qubit q;` is q
            "scalar_index" => true,
            "frames" => Doc::Map(frame_map.into_iter().collect()),
        },
    };
    QuantumDevice::from_json(&document.to_json_text())
}

/// An edge with a stand-in CZ for each coupling
fn get_stand_in_edges(couplings: &[(i64, i64)]) -> IndexMap<String, Doc> {
    let mut edge_map: IndexMap<String, Doc> = IndexMap::new();
    for &pair in couplings {
        // either way round, as a CZ is the same
        for (control, target) in [pair, (pair.1, pair.0)] {
            let (parent, child) = (get_element_name(control), get_element_name(target));
            let edge = format!("{parent}_{child}");
            edge_map.insert(edge.clone(), get_stand_in_edge(&edge, parent, child));
        }
    }
    edge_map
}

/// An edge whose CZ plays the stand-in pulse
fn get_stand_in_edge(edge: &str, parent: String, child: String) -> Doc {
    object! {
        "edge_type" => "CompositeSquareEdge",
        "parent_element_name" => parent,
        "child_element_name" => child,
        "cz" => object! {
            "parent_phase_correction" => 0.0,
            "child_phase_correction" => 0.0,
            "flux_pulse" => object! {
                "wait_time" => Doc::Int(0),
                "port" => format!("gate:{edge}:fl"),
                "clock" => "cl0.baseband",
                "samples" => get_stand_in_samples(),
            },
        },
    }
}

/// The samples of the stand-in pulse, as a value of a document
fn get_stand_in_samples() -> Doc {
    Doc::List(STAND_IN_SAMPLES.iter().map(|&s| s.into()).collect())
}

/// The frames a circuit may play on, each with those of the elements it acts on
fn get_reading_frames(
    frames: &[(String, String, f64)],
    element_names: &[String],
) -> IndexMap<String, Doc> {
    let mut frame_map: IndexMap<String, Doc> = IndexMap::new();
    for (name, port, frequency) in frames {
        let qubit_ids = match Frame::from_name(name) {
            Some(frame) => frame.qubit_ids,
            None => Vec::new(),
        };
        let mut elements: Vec<Doc> = Vec::new();
        for qubit_id in qubit_ids {
            let element = get_element_name(qubit_id);
            if element_names.contains(&element) {
                elements.push(element.into());
            }
        }
        frame_map.insert(
            name.clone(),
            object! {
                "port" => port.as_str(),
                "clock" => port.replace(':', "."),
                "frequency" => *frequency,
                "elements" => elements,
            },
        );
    }
    frame_map
}

/// A transmon with a stand-in pulse for each thing done to it
fn get_stand_in_element(name: &str) -> Doc {
    object! {
        "element_type" => "BasicTransmonElement",
        "name" => name,
        "ports" => object! {
            "microwave" => format!("gate:{name}:mw"),
            "readout" => format!("gate:{name}:res"),
            "flux" => format!("gate:{name}:fl"),
        },
        "reset" => object! { "duration" => TIMEGRID },
        "rz" => object! { "duration" => TIMEGRID },
        "clock_freqs" => object! { "f01" => 5e9, "readout" => 7e9 },
        "rxy" => object! { "samples" => get_stand_in_samples() },
        "measure" => object! {
            "pulse_amp" => 0.1,
            "pulse_duration" => TIMEGRID,
            "acq_delay" => TIMEGRID,
            "integration_time" => TIMEGRID,
            "reset_clock_phase" => false,
        },
    }
}

/// Keeps the configuration, dropping the one used longest ago if the cache is full
fn keep_cached(cache: &Cache, key: ReadingKey, device: Arc<QuantumDevice>) {
    let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
    if cache.len() >= CACHE_SIZE {
        cache.remove(0);
    }
    cache.push((key, device));
}
