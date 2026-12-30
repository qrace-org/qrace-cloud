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

//! What a compiled schedule plays, on the clusters' grid of samples, and what each qubit gets
//! of it

#![allow(dead_code)]

use std::collections::BTreeMap;

use qrace_control::schedule::{self, Complex64, PulseOperation, TimedSchedule};
use serde_json::Value;

/// the clusters' sampling interval, in seconds
const SAMPLE: f64 = 1e-9;
/// how far apart samples, frequencies, in hertz, and phases, in turns, may be and be equal
const SAMPLE_TOLERANCE: f64 = 1e-9;
const FREQUENCY_TOLERANCE: f64 = 1e-3;
const PHASE_TOLERANCE: f64 = 1e-6;

/// A pulse as played, its times in samples
#[derive(Debug, Clone)]
pub struct Pulse {
    pub start: i64,
    pub port: String,
    pub clock: String,
    pub samples: Vec<Complex64>,
}

/// A change of a clock: its phase reset to 0, shifted by turns, or its frequency set, to its
/// own again where none
#[derive(Debug, Clone, Default)]
pub struct ClockChange {
    pub start: i64,
    pub clock: String,
    pub is_reset: bool,
    pub phase_shift: f64,
    pub frequency: Option<f64>,
    pub is_frequency_set: bool,
}

/// An acquisition as made, its times in samples
#[derive(Debug, Clone)]
pub struct Acquisition {
    pub start: i64,
    pub duration: i64,
    pub port: String,
    pub clock: String,
    pub bin_mode: String,
    pub protocol: String,
}

/// What a compiled schedule plays, each in the order of its start
#[derive(Debug, Clone, Default)]
pub struct Timeline {
    pub pulses: Vec<Pulse>,
    pub clock_changes: Vec<ClockChange>,
    pub acquisitions: Vec<Acquisition>,
    /// each clock's frequency where no change sets it, in hertz
    pub frequencies: BTreeMap<String, f64>,
}

/// The nearest whole number of samples in the seconds
fn samples_in(seconds: f64) -> i64 {
    (seconds / SAMPLE).round_ties_even() as i64
}

/// What a schedule qrace-control compiled for a device plays
pub fn get_timeline(timed: &TimedSchedule) -> Timeline {
    let mut timeline = Timeline {
        frequencies: timed.clocks.clone(),
        ..Timeline::default()
    };
    for timed_operation in &timed.operations {
        let start = samples_in(timed_operation.time);
        let operation = &timed_operation.operation;
        let count = samples_in(schedule::get_duration(operation));
        match operation {
            PulseOperation::IdlePulse { .. } => {}
            PulseOperation::ShiftClockPhase { phase_shift, clock } => {
                timeline.clock_changes.push(ClockChange {
                    start,
                    clock: clock.clone(),
                    phase_shift: phase_shift / 360.0,
                    ..ClockChange::default()
                });
            }
            PulseOperation::SetClockFrequency { clock, frequency } => {
                timeline.clock_changes.push(ClockChange {
                    start,
                    clock: clock.clone(),
                    frequency: *frequency,
                    is_frequency_set: true,
                    ..ClockChange::default()
                });
            }
            PulseOperation::SquarePulse {
                amplitude,
                port,
                clock,
                phase,
                ..
            } => timeline.pulses.push(Pulse {
                start,
                port: port.clone(),
                clock: clock.clone(),
                samples: vec![amplitude * rotation(phase.to_radians()); count.max(0) as usize],
            }),
            PulseOperation::NumericalPulse {
                samples,
                amplitude,
                port,
                clock,
                phase,
                ..
            } => timeline.pulses.push(Pulse {
                start,
                port: port.clone(),
                clock: clock.clone(),
                samples: samples
                    .iter()
                    .take(count.max(0) as usize)
                    .map(|sample| sample * amplitude * rotation(phase.to_radians()))
                    .collect(),
            }),
            PulseOperation::IqIntegration { port, clock, .. } => {
                timeline.acquisitions.push(Acquisition {
                    start,
                    duration: count,
                    port: port.clone(),
                    clock: clock.clone(),
                    // the name qblox-scheduler gave the protocol, as the snapshots have it
                    protocol: "SSBIntegrationComplex".to_owned(),
                    bin_mode: "append".to_owned(),
                });
            }
            other => panic!("the timeline holds no {other:?}"),
        }
    }
    timeline
}

/// The unit complex number at the angle, in radians
fn rotation(angle: f64) -> Complex64 {
    Complex64::new(angle.cos(), angle.sin())
}

/// The timeline of a snapshot, without its resets
pub fn to_timeline(snapshot: &Value, waveforms: &Value) -> Timeline {
    let text = |value: &Value| value.as_str().expect("a string").to_owned();
    let number = |value: &Value| value.as_f64().expect("a number");
    let whole = |value: &Value| value.as_i64().expect("a whole number");
    let list = |value: &Value| value.as_array().expect("a list").clone();
    Timeline {
        frequencies: snapshot["frequencies"]
            .as_object()
            .expect("frequencies")
            .iter()
            .map(|(clock, frequency)| (clock.clone(), number(frequency)))
            .collect(),
        pulses: list(&snapshot["pulses"])
            .iter()
            .map(|pulse| Pulse {
                start: whole(&pulse["start"]),
                port: text(&pulse["port"]),
                clock: text(&pulse["clock"]),
                samples: list(&waveforms[&text(&pulse["waveform"])])
                    .iter()
                    .map(|sample| Complex64::new(number(&sample[0]), number(&sample[1])))
                    .collect(),
            })
            .collect(),
        clock_changes: list(&snapshot["clock_changes"])
            .iter()
            .map(|change| ClockChange {
                start: whole(&change["start"]),
                clock: text(&change["clock"]),
                is_reset: change["is_reset"].as_bool().unwrap_or(false),
                phase_shift: change["phase_shift"].as_f64().unwrap_or(0.0),
                frequency: change["frequency"].as_f64(),
                is_frequency_set: change["is_frequency_set"].as_bool().unwrap_or(false),
            })
            .collect(),
        acquisitions: list(&snapshot["acquisitions"])
            .iter()
            .map(|acquisition| Acquisition {
                start: whole(&acquisition["start"]),
                duration: whole(&acquisition["duration"]),
                port: text(&acquisition["port"]),
                clock: text(&acquisition["clock"]),
                bin_mode: text(&acquisition["bin_mode"]),
                protocol: text(&acquisition["protocol"]),
            })
            .collect(),
    }
}

/// The clocks of a timeline, their phases in turns and their frequencies at each sample, as the
/// clusters' oscillators keep them: phase continuous across a change of frequency, from 0 at
/// the start of each repetition
struct Clocks {
    /// each change's sample, phase then and frequency after it
    states: BTreeMap<String, Vec<(i64, f64, f64)>>,
}

impl Clocks {
    /// The clocks' states after each of the timeline's changes
    fn new(timeline: &Timeline) -> Self {
        let mut states: BTreeMap<String, Vec<(i64, f64, f64)>> = timeline
            .frequencies
            .iter()
            .map(|(clock, frequency)| (clock.clone(), vec![(0, 0.0, *frequency)]))
            .collect();
        let mut changes: Vec<&ClockChange> = timeline.clock_changes.iter().collect();
        changes.sort_by_key(|change| change.start);
        for change in changes {
            let Some(clock) = states.get_mut(&change.clock) else {
                continue;
            };
            let (start, phase, mut frequency) = state_at(clock, change.start);
            let mut phase = advanced(phase, frequency, change.start - start);
            if change.is_reset {
                phase = 0.0;
            }
            phase = (phase + change.phase_shift).rem_euclid(1.0);
            if change.is_frequency_set {
                frequency = change
                    .frequency
                    .unwrap_or_else(|| timeline.frequencies[&change.clock]);
            }
            clock.push((change.start, phase, frequency));
        }
        Self { states }
    }

    /// The clock's frequency at the sample
    fn frequency(&self, clock: &str, sample: i64) -> f64 {
        state_at(&self.states[clock], sample).2
    }

    /// The clock's phase at the sample, in turns
    fn phase(&self, clock: &str, sample: i64) -> f64 {
        let (start, phase, frequency) = state_at(&self.states[clock], sample);
        advanced(phase, frequency, sample - start)
    }
}

/// The last change of the clock at or before the sample
fn state_at(states: &[(i64, f64, f64)], sample: i64) -> (i64, f64, f64) {
    let position = states.partition_point(|state| state.0 <= sample);
    states[position.saturating_sub(1)]
}

/// The turns a clock of the frequency makes in the samples, less the whole ones
fn turns(frequency: f64, samples: i64) -> f64 {
    ((frequency * SAMPLE % 1.0) * samples as f64).rem_euclid(1.0)
}

/// The phase, in turns, after the samples
fn advanced(phase: f64, frequency: f64, samples: i64) -> f64 {
    (phase + turns(frequency, samples)).rem_euclid(1.0)
}

/// A pulse or acquisition a qubit gets, with what decides what it does to the qubit
#[derive(Debug, Clone)]
pub struct QubitEvent {
    pub is_pulse: bool,
    pub start: i64,
    pub port: String,
    pub frequency: f64,
    pub samples: Vec<Complex64>,
    /// none for readout, whose acquisition shares the pulse's clock
    pub frame_phase: Option<f64>,
    pub duration: i64,
    pub protocol: String,
    pub bin_mode: String,
}

impl QubitEvent {
    /// Whether it is a pulse or an acquisition, in words
    fn kind(&self) -> &'static str {
        if self.is_pulse {
            "pulse"
        } else {
            "acquisition"
        }
    }

    /// What a difference calls the event
    fn describe(&self) -> String {
        format!("{} on {}", self.kind(), self.port)
    }
}

/// The pulses and acquisitions each qubit gets, in the order they start: a coupler's flux
/// pulses go to both its qubits. A reset plays nothing, so is none
pub fn get_qubit_events(timeline: &Timeline) -> BTreeMap<String, Vec<QubitEvent>> {
    let clocks = Clocks::new(timeline);
    let pulses = timeline.pulses.iter().map(|pulse| {
        let frame_phase = (!pulse.port.ends_with(":res")).then(|| {
            let phase = clocks.phase(&pulse.clock, pulse.start);
            (phase - turns(timeline.frequencies[&pulse.clock], pulse.start)).rem_euclid(1.0)
        });
        QubitEvent {
            is_pulse: true,
            start: pulse.start,
            port: pulse.port.clone(),
            frequency: clocks.frequency(&pulse.clock, pulse.start),
            samples: pulse.samples.clone(),
            frame_phase,
            duration: pulse.samples.len() as i64,
            protocol: String::new(),
            bin_mode: String::new(),
        }
    });
    let acquisitions = timeline.acquisitions.iter().map(|acquisition| QubitEvent {
        is_pulse: false,
        start: acquisition.start,
        port: acquisition.port.clone(),
        frequency: clocks.frequency(&acquisition.clock, acquisition.start),
        samples: Vec::new(),
        frame_phase: None,
        duration: acquisition.duration,
        protocol: acquisition.protocol.clone(),
        bin_mode: acquisition.bin_mode.clone(),
    });
    let mut events: Vec<QubitEvent> = pulses.chain(acquisitions).collect();
    events.sort_by(|a, b| (a.start, a.kind(), &a.port).cmp(&(b.start, b.kind(), &b.port)));
    let mut qubit_events: BTreeMap<String, Vec<QubitEvent>> = BTreeMap::new();
    for event in events {
        let qubits = event.port.split(':').next().unwrap_or_default();
        for qubit in qubits.split('_') {
            qubit_events
                .entry(qubit.to_owned())
                .or_default()
                .push(event.clone());
        }
    }
    qubit_events
}

/// How what each qubit gets of one timeline differs from what it gets of the other, whatever
/// their starts
pub fn get_differences(expected: &Timeline, got: &Timeline) -> Vec<String> {
    let expected = get_qubit_events(expected);
    let got = get_qubit_events(got);
    let mut qubits: Vec<&String> = expected.keys().chain(got.keys()).collect();
    qubits.sort();
    qubits.dedup();
    let mut differences = Vec::new();
    let describe = |events: &[QubitEvent]| -> Vec<String> {
        events.iter().map(QubitEvent::describe).collect()
    };
    for qubit in qubits {
        let wanted = expected.get(qubit).map_or(&[][..], Vec::as_slice);
        let played = got.get(qubit).map_or(&[][..], Vec::as_slice);
        if describe(wanted) != describe(played) {
            differences.push(format!(
                "{qubit} gets {:?}, not {:?}",
                describe(played),
                describe(wanted)
            ));
            continue;
        }
        for (index, (want, play)) in wanted.iter().zip(played).enumerate() {
            differences.extend(
                get_event_differences(want, play)
                    .into_iter()
                    .map(|difference| {
                        format!("{qubit}'s {} #{index}: {difference}", want.describe())
                    }),
            );
        }
    }
    differences
}

/// How the event played differs from the expected one
fn get_event_differences(expected: &QubitEvent, got: &QubitEvent) -> Vec<String> {
    let mut differences = Vec::new();
    let is_same_samples = expected.samples.len() == got.samples.len()
        && expected.samples.iter().zip(&got.samples).all(|(a, b)| {
            let difference = a - b;
            difference.re.hypot(difference.im) <= SAMPLE_TOLERANCE
        });
    if !is_same_samples {
        differences.push(format!(
            "{} samples, not the {} expected",
            got.samples.len(),
            expected.samples.len()
        ));
    }
    let tolerance =
        (1e-9 * expected.frequency.abs().max(got.frequency.abs())).max(FREQUENCY_TOLERANCE);
    if (expected.frequency - got.frequency).abs() > tolerance {
        differences.push(format!(
            "frequency {} Hz, not {} Hz",
            got.frequency, expected.frequency
        ));
    }
    if let (Some(expected_phase), Some(phase)) = (expected.frame_phase, got.frame_phase) {
        let distance = (phase - expected_phase).rem_euclid(1.0);
        if distance.min(1.0 - distance) > PHASE_TOLERANCE {
            differences.push(format!("frame phase {phase} turns, not {expected_phase}"));
        }
    }
    if expected.duration != got.duration {
        differences.push(format!(
            "duration {}, not {}",
            got.duration, expected.duration
        ));
    }
    if expected.protocol != got.protocol || expected.bin_mode != got.bin_mode {
        differences.push("another protocol or bin mode".to_owned());
    }
    differences
}

/// The samples a qubit idles between the start of its first drive or flux pulse and the start
/// of its last readout pulse, in which it decoheres
pub fn get_idle_time(events: &[QubitEvent]) -> i64 {
    let is_readout = |event: &QubitEvent| event.is_pulse && event.port.ends_with(":res");
    let first = events
        .iter()
        .find(|event| event.is_pulse && !event.port.ends_with(":res"));
    let last = events.iter().rev().find(|event| is_readout(event));
    let (Some(first), Some(last)) = (first, last) else {
        return 0;
    };
    if last.start < first.start {
        return 0;
    }
    let (mut idle, mut busy_until) = (0, first.start);
    for event in events {
        if !(first.start..=last.start).contains(&event.start) {
            continue;
        }
        idle += (event.start - busy_until).max(0);
        busy_until = busy_until.max(event.start + event.duration);
    }
    idle
}

/// The samples from the start of each of a qubit's acquisitions back to the start of its
/// readout pulse before it
pub fn get_times_of_flight(events: &[QubitEvent]) -> Vec<i64> {
    let mut times = Vec::new();
    let mut readout_start = None;
    for event in events {
        if event.is_pulse && event.port.ends_with(":res") {
            readout_start = Some(event.start);
        } else if !event.is_pulse
            && let Some(start) = readout_start
        {
            times.push(event.start - start);
        }
    }
    times
}
