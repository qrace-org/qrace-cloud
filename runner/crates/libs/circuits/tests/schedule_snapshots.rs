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

//! Random circuits play on each qubit what they played before the Python backend's refactor of
//! v2026.11
//!
//! The snapshots are of the schedules the backend at e9f2dea1 compiled with quantify-scheduler
//! from the PulseQobjs of the SDK of June 2026. That backend delayed each instruction by a
//! grid interval per instruction before it on its channel, so what is compared is what each
//! qubit gets, and how long it idles, not exactly when.

mod common;
#[path = "common/timeline.rs"]
mod timeline;

use std::collections::BTreeMap;
use std::sync::LazyLock;

use common::{compiler, fixture, load_toml};
use qrace_backend_config::device_parameters::BackendConfig;
use qrace_control::qasm;
use qrace_control::schedule::{self, ConversionOptions, LoopStrategy, QuantumDevice};
use serde_json::Value;
use timeline::{
    Timeline, get_differences, get_idle_time, get_qubit_events, get_timeline, get_times_of_flight,
    to_timeline,
};

/// the samples a qubit may idle longer than it did before the refactor, in which it decoheres a
/// hundredth of its shortest T2 at most
const IDLE_TOLERANCE: i64 = 330;
/// the samples to the nearest point of the clusters' 4 ns grid, at most
const GRID_HALF: i64 = 2;
const SEED: &str = "schedule_snapshots/device.seed.toml";

static SNAPSHOTS: LazyLock<Value> = LazyLock::new(|| {
    let text = std::fs::read_to_string(fixture("schedule_snapshots/pre_refactor.json"))
        .expect("the snapshots");
    serde_json::from_str(&text).expect("the snapshots' JSON")
});

/// The circuits of the snapshots
fn circuits() -> &'static [Value] {
    SNAPSHOTS["circuits"].as_array().expect("circuits")
}

/// What the compiler compiles today of each snapshot's circuit plays, by its name
static TIMELINES: LazyLock<BTreeMap<String, Timeline>> = LazyLock::new(|| {
    let config = BackendConfig::from_toml(&fixture("backend_config.toml"), &fixture(SEED))
        .expect("a backend config");
    let dt = config.general_config.dt;
    let compiler = compiler(config);
    circuits()
        .iter()
        .map(|circuit| {
            let name = circuit["name"].as_str().expect("a name").to_owned();
            let shots = circuit["shots"].as_u64().expect("shots");
            let written = qrace_backend_circuits::QasmCircuit::new(
                name.clone(),
                circuit["qasm"].as_str().expect("a program"),
                circuit["num_clbits"].as_u64(),
            );
            let experiments = compiler
                .to_circuit_experiments(&[written], shots, 2)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            let program = qasm::parse(&experiments[0].schedule.qasm).expect("a program");
            let mut options = ConversionOptions::default();
            options.time_step = Some(dt);
            options.device = Some(QuantumDevice::clone(compiler.device_config()));
            options.loop_strategy = Some(LoopStrategy::Unrolled);
            let mut converted =
                schedule::convert_to_schedule_with(&program, &options).expect("a schedule");
            converted.repetitions = u32::try_from(shots).expect("shots");
            let timed = schedule::compile_to_device(&converted, compiler.device_config())
                .expect("a timed schedule");
            (name, get_timeline(&timed))
        })
        .collect()
});

/// The timeline the snapshot holds of the circuit
fn expected(circuit: &Value) -> Timeline {
    to_timeline(&circuit["timeline"], &SNAPSHOTS["waveforms"])
}

/// The same pulses and acquisitions, in the same order, each the same samples at the same
/// frequency and frame phase; a reset, which waited 300 us then and does now, plays nothing
/// either way
#[test]
fn each_qubit_gets_what_it_got_before_the_refactor() {
    assert_eq!(circuits().len(), 24);
    for circuit in circuits() {
        let name = circuit["name"].as_str().unwrap();

        let differences = get_differences(&expected(circuit), &TIMELINES[name]);

        assert!(
            differences.is_empty(),
            "{name}: {}\n{}",
            circuit["qasm"],
            differences.join("\n")
        );
    }
}

#[test]
fn no_qubit_idles_longer_than_before_the_refactor() {
    for circuit in circuits() {
        let name = circuit["name"].as_str().unwrap();
        let before = get_qubit_events(&expected(circuit));

        for (qubit, events) in get_qubit_events(&TIMELINES[name]) {
            let then = get_idle_time(before.get(&qubit).map_or(&[][..], Vec::as_slice));
            let now = get_idle_time(&events);

            assert!(
                now <= then + IDLE_TOLERANCE,
                "{name}: {qubit} idles {now} ns, then {then} ns"
            );
        }
    }
}

/// Before the refactor, they started 2 to 6 ns after it, by how many instructions their channel
/// had before them
#[test]
fn acquisitions_start_the_calibrated_delay_after_their_readout_pulses() {
    let seed = load_toml(&fixture(SEED));
    let resonators = seed["calibration_config"]["readout_resonator"]
        .as_array()
        .unwrap();
    let acq_delays: BTreeMap<String, f64> = resonators
        .iter()
        .map(|resonator| {
            (
                resonator["id"].as_str().unwrap().to_owned(),
                resonator["acq_delay"].as_f64().unwrap() * 1e9,
            )
        })
        .collect();

    for (name, timeline) in TIMELINES.iter() {
        for (qubit, events) in get_qubit_events(timeline) {
            let times = get_times_of_flight(&events);
            assert!(
                times
                    .iter()
                    .all(|time| (*time as f64 - acq_delays[&qubit]).abs() <= GRID_HALF as f64),
                "{name}: {qubit} {times:?}"
            );
        }
    }
}
