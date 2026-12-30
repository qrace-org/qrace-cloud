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

//! What a device's circuits compile to, without running the twin

mod common;
#[path = "common/played.rs"]
mod played;

use std::sync::{Arc, LazyLock};

use common::{compiler, config_of, fixture, get_qasm, load_toml};
use played::{name, played, timed};
use qrace_backend_circuits::defcals::{add_pulse_calibration, get_pulse_calibration};
use qrace_backend_circuits::{
    CircuitExperiment, CompiledProgram, Compiler, QasmCircuit, RELAXATION_DURATION,
};
use qrace_backend_config::device_parameters::{BackendConfig, DeviceCalibration, PhaseDirection};
use qrace_control::schedule::{self, PulseOperation};
use serde_json::{Value, json};

const SHOTS: u64 = 200;

/// A test chip's backend config, both qubits' phases turning the way given
fn chip_config(seed: &str, phase_direction: Option<PhaseDirection>) -> BackendConfig {
    let mut config = config_of("backend_config.simq2.toml", &load_toml(&fixture(seed)));
    if let Some(direction) = phase_direction {
        for qubit in ["q12", "q13"] {
            config
                .device_config
                .phase_directions
                .insert(qubit.to_owned(), direction);
        }
    }
    config
}

/// The compiler of the simulated chip device, calibrated by the 2-qubit seed
static EXECUTOR: LazyLock<Compiler> =
    LazyLock::new(|| compiler(chip_config("sim_2q.seed.toml", None)));

/// The compiled experiment of a circuit of the statements, or why there is none
fn experiment(
    compiler: &Compiler,
    body: &str,
    num_clbits: u64,
) -> Result<CircuitExperiment<CompiledProgram>, String> {
    let circuit = QasmCircuit::new("x", get_qasm(body, num_clbits), Some(num_clbits));
    compiler
        .to_circuit_experiments(&[circuit], SHOTS, 2)
        .map(|mut experiments| experiments.remove(0))
        .map_err(|error| error.to_string())
}

/// What is played of a circuit on two bits but its idles and phase shifts: each operation's
/// name, port, and its start and duration in ns, from the end of the shot's relaxation
fn get_played(body: &str) -> Vec<(&'static str, String, i64, i64)> {
    played(&get_qasm(body, 2), EXECUTOR.device_config(), true)
        .into_iter()
        .filter(|op| op.name != "ShiftClockPhase")
        .map(|op| (op.name, op.port.unwrap_or_default(), op.time, op.duration))
        .collect()
}

#[test]
fn the_measurements_of_a_run_of_them_start_together() {
    let played =
        get_played("h $0;\nh $1;\ncz $0, $1;\nh $1;\nc[0] = measure $0;\nc[1] = measure $1;");

    let times: Vec<i64> = played
        .iter()
        .filter(|op| op.0 == "SquarePulse")
        .map(|op| op.2)
        .collect();
    let [first, second] = times[..] else {
        panic!("{played:?}");
    };
    assert_eq!(first, second);
}

#[test]
fn a_circuit_on_a_frame_the_device_lacks_is_refused() {
    let body = "defcalgrammar \"openpulse\";\ncal { play(q15_drive, constant(0.1, 4dt)); }\n\
                c[0] = measure $0;";

    let error = experiment(&EXECUTOR, body, 1).unwrap_err();

    assert!(error.contains("frame q15_drive is not one of"), "{error}");
}

/// qrace-control plays one sample a nanosecond, so they would play at the wrong rate
#[test]
fn waveforms_of_another_sample_time_than_controls_are_refused() {
    let mut config = chip_config("sim_2q.seed.toml", None);
    config.general_config.dt = 2e-9;
    let executor = compiler(config);
    let body = "defcalgrammar \"openpulse\";\ncal { play(q12_drive, constant(0.1, 4dt)); }\n\
                c[0] = measure $0;";

    let error = experiment(&executor, body, 1).unwrap_err();

    assert_eq!(
        error,
        "a block's samples are 2e-09 s apart, but qrace-control plays one a nanosecond"
    );
}

#[test]
fn a_circuit_on_a_qubit_the_device_lacks_is_refused() {
    experiment(&EXECUTOR, "x $2;\nc[0] = measure $2;", 1).unwrap_err();
}

/// A config may hold the graph as networkx's node-link data
#[test]
fn the_hardware_configs_graph_is_read_as_the_pairs_control_takes() {
    let text = std::fs::read_to_string(fixture("dummy-hardware-config.json")).unwrap();
    let document: Value = serde_json::from_str(&text).unwrap();
    let links: Vec<Value> = document["connectivity"]["graph"]["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| json!([link["source"], link["target"]]))
        .collect();

    let graph = &EXECUTOR.hardware_document()["connectivity"]["graph"];

    assert_eq!(graph, &Value::Array(links));
}

/// For a hardware config that wires only the output
#[test]
fn a_readout_module_with_no_input_wired_reads_through_its_first() {
    let experiment = experiment(&EXECUTOR, "c[0] = measure $0;", 1).unwrap();

    let instructions = &experiment.schedule.runs[0]["clusterA"];
    let document = serde_json::to_value(instructions).unwrap();
    let sequencers = document["modules"]["17"]["sequencers"].as_object().unwrap();
    assert_eq!(sequencers.len(), 1);
    let sequencer = sequencers.values().next().unwrap();
    assert_eq!(
        sequencer["settings"]["connected_input_indices"],
        json!([0, 1])
    );
}

/// Each shot lasts the shot of its program, about the half millisecond it idles
#[test]
fn a_shot_lasts_about_the_half_millisecond_it_idles() {
    let experiment = experiment(
        &EXECUTOR,
        "x $0;\nc[0] = measure $0;\nc[1] = measure $1;",
        2,
    )
    .unwrap();

    let expected = SHOTS as f64 * 503e-6;
    assert!((experiment.duration - expected).abs() <= 0.01 * expected);
}

/// The operations of a circuit that measures both qubits after the body, but the idles, each
/// with its name, time, port, clock, phase shift and samples
fn timed_operations(
    compiler: &Compiler,
    body: &str,
) -> Vec<(String, String, String, &'static str, String)> {
    let body = format!("{body}\nc[0] = measure $0;\nc[1] = measure $1;");
    let mut operations: Vec<_> = timed(&get_qasm(&body, 2), compiler.device_config())
        .into_iter()
        .filter(|op| name(&op.operation) != "IdlePulse")
        .map(|op| {
            let (shift, samples) = match &op.operation {
                PulseOperation::ShiftClockPhase { phase_shift, .. } => {
                    (*phase_shift, String::new())
                }
                PulseOperation::NumericalPulse { samples, .. } => (0.0, format!("{samples:?}")),
                _ => (0.0, String::new()),
            };
            (
                format!("{:.12}", op.time),
                schedule::get_port(&op.operation).map_or_else(String::new, Into::into),
                schedule::get_clock(&op.operation).map_or_else(String::new, Into::into),
                name(&op.operation),
                format!("{shift} {samples}"),
            )
        })
        .collect();
    operations.sort();
    operations
}

/// The same pulses at the same times, also where a shift moves the carrier ahead, whose gates'
/// and cal blocks' shifts are negated, though not the CZ's corrections
#[test]
fn a_published_defcal_plays_what_its_gate_plays() {
    for phase_direction in [None, Some(PhaseDirection::Ahead)] {
        let device = compiler(chip_config("sim_2q.seed.toml", phase_direction));
        let (_, defcals) =
            get_pulse_calibration(device.backend_config(), Some(device.hardware_document()))
                .unwrap();
        let programs: Vec<&str> = defcals.iter().map(|d| d.program.as_str()).collect();
        let programs = programs.join("\n");
        for statement in ["x $0;", "sx $1;", "rz(0.3) $0;", "cz $0, $1;", "cz $1, $0;"] {
            let by_gate = timed_operations(&device, statement);
            let by_defcal = timed_operations(
                &device,
                &format!("defcalgrammar \"openpulse\";\n{programs}\n{statement}"),
            );

            assert_eq!(by_defcal, by_gate, "{statement} {phase_direction:?}");
        }
    }
}

/// Where its backend config sets pulse limits, as it then takes pulse-level jobs
#[test]
fn a_device_publishes_its_frames_and_its_gates_defcals() {
    let config = EXECUTOR.backend_config().clone();
    let calibration = DeviceCalibration::from_config(&config).unwrap();
    let unchanged = EXECUTOR.add_pulse_calibration(calibration.clone()).unwrap();
    assert_eq!(
        serde_json::to_value(&unchanged).unwrap(),
        serde_json::to_value(&calibration).unwrap()
    );
    let mut limited = BackendConfig::clone(&config);
    let limits = load_toml(&fixture("backend_config.toml"))["pulse_limits"].clone();
    limited.pulse_limits = Some(serde_json::from_value(limits).unwrap());

    let calibration = add_pulse_calibration(
        calibration,
        &Arc::new(limited),
        Some(EXECUTOR.hardware_document()),
    )
    .unwrap();

    let frames: Vec<String> = calibration
        .frames
        .unwrap()
        .into_iter()
        .map(|frame| frame.name)
        .collect();
    assert_eq!(
        frames,
        [
            "q12_drive",
            "q12_q13_coupler",
            "q12_readout",
            "q13_drive",
            "q13_readout"
        ]
    );
    let mut defcals: Vec<(String, Vec<i64>)> = calibration
        .defcals
        .unwrap()
        .into_iter()
        .map(|defcal| (defcal.gate, defcal.qubits))
        .collect();
    defcals.sort();
    let expected = [
        ("cz", vec![0, 1]),
        ("cz", vec![1, 0]),
        ("rz", vec![0]),
        ("rz", vec![1]),
        ("sx", vec![0]),
        ("sx", vec![1]),
        ("x", vec![0]),
        ("x", vec![1]),
    ]
    .map(|(gate, qubits)| (gate.to_owned(), qubits));
    assert_eq!(defcals, expected);
}

/// The first operation of a shot waits RELAXATION_DURATION, so that a shot does not start in
/// the state the last one left
#[test]
fn each_shot_starts_after_the_qubits_relax() {
    let played = get_played("c[0] = measure $0;");

    assert_eq!(played.len(), 2);
    let relaxation = (RELAXATION_DURATION * 1e9).round() as i64;
    let operations = timed(&get_qasm("c[0] = measure $0;", 2), EXECUTOR.device_config());
    let first = operations
        .iter()
        .find(|op| !["IdlePulse", "ShiftClockPhase"].contains(&name(&op.operation)))
        .unwrap();
    assert_eq!((first.time * 1e9).round() as i64, relaxation);
}

#[test]
fn a_barrier_lines_its_qubits_up_on_control() {
    let played = get_played("x $0;\nbarrier $0, $1;\nx $1;\nx $1;");

    let times: Vec<i64> = played.iter().map(|op| op.2).collect();
    assert_eq!(times, [0, 28, 56]);
}

#[test]
fn measurements_of_one_qubit_follow_each_other_on_control() {
    let played = get_played("c[0] = measure $0;\nc[1] = measure $0;");

    let ends: Vec<i64> = played
        .iter()
        .filter(|op| op.0 == "IQIntegration")
        .map(|op| op.2 + op.3)
        .collect();
    let starts: Vec<i64> = played
        .iter()
        .filter(|op| op.0 == "SquarePulse")
        .map(|op| op.2)
        .collect();
    assert_eq!((ends.len(), starts.len()), (2, 2));
    assert_eq!(starts[1], ends[0]);
}

/// A measurement holds its bit
#[test]
fn two_measurements_into_one_bit_keep_their_order() {
    let played = get_played("c[0] = measure $0;\nc[0] = measure $1;");

    let end = played
        .iter()
        .find(|op| op.0 == "IQIntegration" && op.1 == "q12:res")
        .map(|op| op.2 + op.3)
        .unwrap();
    let start = played
        .iter()
        .find(|op| op.0 == "SquarePulse" && op.1 == "q13:res")
        .map(|op| op.2)
        .unwrap();
    assert_eq!(start, end);
}

/// A delay is rounded to 4 ns, a reset waits 300 us, and an rz plays nothing but takes one
/// 4 ns interval
#[test]
fn waits_are_on_the_4ns_grid_and_follow_each_other() {
    for (body, expected) in [
        ("delay[1ns] $0;\nx $0;", 0),
        ("delay[7ns] $0;\nx $0;", 8),
        ("delay[1us] $0;\ndelay[1us] $0;\nx $0;", 2000),
        ("reset $0;\nx $0;", 300_000),
        ("rz(0.5) $0;\nx $0;", 4),
    ] {
        let played = get_played(body);

        let [pulse] = &played[..] else {
            panic!("{body}: {played:?}");
        };
        assert_eq!(
            (pulse.0, pulse.1.as_str(), pulse.2),
            ("NumericalPulse", "q12:mw", expected),
            "{body}"
        );
    }
}

/// Each gate runs as late as the next on its qubits lets it, so q12's rotation waits out q13's
/// reset instead of holding its state through it
#[test]
fn a_reset_of_one_qubit_leaves_no_other_idle_on_control() {
    let played: Vec<_> = get_played("x $0;\nreset $1;\nc[0] = measure $0;\nc[1] = measure $1;")
        .into_iter()
        .filter(|op| op.0 != "IQIntegration")
        .collect();

    let [rotation, first_measure, second_measure] = &played[..] else {
        panic!("{played:?}");
    };
    assert_eq!((first_measure.2, second_measure.2), (300_000, 300_000));
    assert_eq!(
        (rotation.0, rotation.1.as_str(), rotation.2),
        ("NumericalPulse", "q12:mw", 300_000 - 28)
    );
}

#[test]
fn each_qubits_last_gate_ends_with_the_circuit_on_control() {
    let played = get_played("x $0;\ndelay[1us] $1;");

    let [pulse] = &played[..] else {
        panic!("{played:?}");
    };
    assert_eq!((pulse.0, pulse.1.as_str()), ("NumericalPulse", "q12:mw"));
    assert_eq!(pulse.2 + pulse.3, 1000);
}

/// A CZ, its waits and phase corrections included, runs between the gates around it
#[test]
fn a_gate_ends_where_the_next_on_its_qubits_starts_on_control() {
    let played = get_played("x $0;\ncz $0, $1;\nx $1;");

    let is_drive = |port: &str| ["q12:mw", "q13:mw"].contains(&port);
    let drives: Vec<_> = played.iter().filter(|op| is_drive(&op.1)).collect();
    let flux: Vec<_> = played.iter().filter(|op| !is_drive(&op.1)).collect();
    let [before, after] = drives[..] else {
        panic!("{played:?}");
    };
    assert!(before.2 + before.3 <= flux.iter().map(|op| op.2).min().unwrap());
    assert!(flux.iter().map(|op| op.2 + op.3).max().unwrap() <= after.2);
    assert_eq!(
        after.2 + after.3,
        played.iter().map(|op| op.2 + op.3).max().unwrap()
    );
}
