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

//! The pulses of a device's gates and cal blocks as qrace-control plays them

mod common;
#[path = "common/played.rs"]
mod played;

use common::{config_of, gate_level_config, gate_level_seed, get_qasm, hardware_config};
use indexmap::IndexMap;
use played::{Played, played};
use qrace_backend_circuits::defcals::get_pulse_calibration;
use qrace_backend_circuits::{
    QasmCircuit, get_ahead_qubits, get_device, get_device_config, get_element_name,
    get_frame_frequencies, read_circuit,
};
use qrace_backend_config::device_parameters::{BackendConfig, FrameKind, PhaseDirection};
use qrace_control::schedule::PulseOperation;

/// What qrace-control plays of the statements, with one bit
fn get_played(config: &BackendConfig, body: &str, shifts: bool) -> Vec<Played> {
    let device = get_device_config(config, None).unwrap();
    let program = get_qasm(&format!("defcalgrammar \"openpulse\";\n{body}"), 1);
    played(&program, &device, shifts)
}

/// The backend config, a phase shift moving q12's carrier ahead
fn ahead_config() -> BackendConfig {
    let mut config = gate_level_config();
    config.device_config.phase_directions =
        IndexMap::from([("q12".to_owned(), PhaseDirection::Ahead)]);
    config
}

/// Asserts the two are within a millionth of each other
fn approx(got: f64, expected: f64) {
    let tolerance = (1e-6 * expected.abs()).max(1e-12);
    assert!(
        (got - expected).abs() <= tolerance,
        "{got} is not {expected}"
    );
}

/// The ports played on, in order
fn ports(played: &[Played]) -> Vec<&str> {
    played.iter().filter_map(|op| op.port.as_deref()).collect()
}

#[test]
fn cz_runs_on_the_coupler_of_its_qubits_in_either_order() {
    let config = gate_level_config();
    for (control, target) in [(0, 1), (1, 0)] {
        let played = get_played(&config, &format!("cz ${control}, ${target};"), false);

        assert_eq!(ports(&played), ["q12_q13:fl"]);
    }
}

/// Each correction is its control's or its target's, as the calibration names them, or else as
/// the coupler's name orders its qubits
#[test]
fn a_czs_phase_corrections_go_to_its_qubits_by_role() {
    for roles in [None, Some(("q13", "q12"))] {
        let mut seed = gate_level_seed();
        let coupler = &mut seed["calibration_config"]["coupler"][0];
        if let Some((control, target)) = roles {
            coupler["control_qubit"] = control.into();
            coupler["target_qubit"] = target.into();
        }
        let corrections = [
            coupler["control_rz_lambda"].as_f64().unwrap(),
            coupler["target_rz_lambda"].as_f64().unwrap(),
        ];
        let config = config_of("backend_config.toml", &seed);

        let device = get_device(&config).unwrap();
        let got = device.get_coupler(12, 13).unwrap();

        let expected = match roles {
            None => [corrections[0], corrections[1]],
            Some(_) => [corrections[1], corrections[0]],
        };
        approx(got.parent_phase, expected[0]);
        approx(got.child_phase, expected[1]);
    }
}

#[test]
fn a_couplers_cz_plays_at_its_calibrated_frequency() {
    let config = gate_level_config();
    let frequency = gate_level_seed()["calibration_config"]["coupler"][0]["frequency"]
        .as_f64()
        .unwrap();

    let device = get_device(&config).unwrap();

    approx(device.get_coupler(12, 13).unwrap().frequency, frequency);
    approx(
        get_frame_frequencies(&config).unwrap()["q12_q13_coupler"],
        frequency,
    );
}

#[test]
fn transmons_are_named_as_the_hardware_config_names_ports() {
    assert_eq!(get_element_name(6), "q06");
    assert_eq!(get_element_name(12), "q12");
}

#[test]
fn a_pulse_block_follows_what_precedes_it_and_runs_its_frames_side_by_side() {
    let block = "cal { play(q12_drive, constant(0.1, 12dt)); \
                 play(q12_readout, constant(0.2, 20dt)); \
                 play(q12_q13_coupler, constant(0.1, 4dt)); }";

    let played = get_played(&gate_level_config(), &format!("x $0;\n{block}"), false);

    let end = played[0].time + played[0].duration;
    let mut got: Vec<(&str, i64)> = played[1..]
        .iter()
        .map(|op| (op.port.as_deref().unwrap(), op.time))
        .collect();
    got.sort_unstable();
    assert_eq!(
        got,
        [("q12:mw", end), ("q12:res", end), ("q12_q13:fl", end)]
    );
}

/// A frame's next operation starts on the 4 ns grid after its last ends, and a phase update
/// takes a grid interval, as a sequencer takes one update at a time
#[test]
fn operations_of_a_frame_follow_each_other_on_the_time_grid() {
    let block = "cal {\n    play(q12_drive, constant(0.1, 10dt));\n    \
                 shift_phase(q12_drive, 0.5);\n    play(q12_readout, constant(0.2, 20dt));\n    \
                 c[0] = capture_v1(q12_readout, 16dt);\n}";

    let played = get_played(&gate_level_config(), block, true);

    let start = played.iter().map(|op| op.time).min().unwrap();
    let time_of = |name: &str, place: &str| {
        let op = played
            .iter()
            .rfind(|op| op.name == name && op.port.as_ref().or(op.clock.as_ref()).unwrap() == place)
            .unwrap();
        op.time - start
    };
    assert_eq!(time_of("ShiftClockPhase", "q12.01"), 12);
    assert_eq!(time_of("IQIntegration", "q12:res"), 20);
}

/// A gate on q12 waits for the block's q12 frames to be done; one on q13, which the block does
/// not play on, runs beside it
#[test]
fn a_pulse_block_holds_only_the_transmons_of_its_frames() {
    let block = "cal {\n    play(q12_drive, constant(0.1, 8dt));\n    \
                 play(q12_readout, constant(0.2, 20dt));\n    \
                 c[0] = capture_v1(q12_readout, 16dt);\n}";

    let played = get_played(
        &gate_level_config(),
        &format!("{block}\nx $0;\nx $1;"),
        false,
    );

    let start = played.iter().map(|op| op.time).min().unwrap();
    let on = |port: &str| -> Vec<&Played> {
        played
            .iter()
            .filter(|op| op.port.as_deref() == Some(port))
            .collect()
    };
    let after = *on("q12:mw").last().unwrap();
    let [beside] = on("q13:mw")[..] else {
        panic!("{played:?}");
    };
    assert_eq!(after.time - start, 36);
    assert_eq!(beside.time, after.time);
}

/// Each shot runs the program anew, so a frame's frequency a block changes is set to its
/// calibrated one as the shot starts
#[test]
fn a_frame_whose_frequency_changes_starts_each_shot_at_its_own() {
    let config = gate_level_config();
    let calibrated = get_frame_frequencies(&config).unwrap()["q12_drive"];

    let played = get_played(&config, "cal { shift_frequency(q12_drive, -1e6); }", true);

    let settings: Vec<(i64, f64)> = played
        .iter()
        .filter_map(|op| match &op.operation {
            PulseOperation::SetClockFrequency { frequency, .. } => {
                Some((op.time, frequency.unwrap()))
            }
            _ => None,
        })
        .collect();
    let [first, second] = settings[..] else {
        panic!("{played:?}");
    };
    assert!(first.0 < 0 && 0 <= second.0);
    approx(first.1, calibrated);
    approx(second.1, calibrated - 1e6);
}

#[test]
fn the_published_frames_are_those_a_job_plays_on() {
    let config = gate_level_config();

    let (frames, _) = get_pulse_calibration(&config, None).unwrap();

    let by_name: IndexMap<&str, _> = frames
        .iter()
        .map(|frame| (frame.name.as_str(), frame))
        .collect();
    let mut names: Vec<&str> = by_name.keys().copied().collect();
    let mut expected: Vec<String> = get_frame_frequencies(&config)
        .unwrap()
        .into_keys()
        .collect();
    names.sort_unstable();
    expected.sort_unstable();
    assert_eq!(names, expected);
    let q13_drive = by_name["q13_drive"];
    assert_eq!(
        (q13_drive.kind, &q13_drive.qubits[..], q13_drive.frequency),
        (FrameKind::Drive, &[1][..], 5.2e9)
    );
    assert_eq!(by_name["q12_q13_coupler"].qubits, [0, 1]);
    // its coupler is not calibrated, so its frame has no frequency to play at
    assert!(!by_name.contains_key("q12_q14_coupler"));
}

/// The gate-level seed's q14 is driven at 4.7 GHz, above the dummy clusters' LO of 4.644 GHz;
/// q12 and q13 below theirs
#[test]
fn a_phase_shift_moves_a_carrier_ahead_whose_lo_sits_below_it_or_as_configured() {
    let hardware = hardware_config();
    let config = gate_level_config();
    let mut configured = gate_level_config();
    configured.device_config.phase_directions = IndexMap::from([
        ("q12".to_owned(), PhaseDirection::Ahead),
        ("q14".to_owned(), PhaseDirection::Behind),
    ]);
    let device = get_device(&config).unwrap();
    let ahead = |config: &BackendConfig, hardware| -> Vec<i64> {
        get_ahead_qubits(&device, config, hardware)
            .into_iter()
            .collect()
    };

    assert_eq!(ahead(&config, Some(&hardware)), [14]);
    assert!(ahead(&config, None).is_empty());
    for hardware in [Some(&hardware), None] {
        assert_eq!(ahead(&configured, hardware), [12]);
    }
}

/// Each phase shift's clock and angle, in order
fn shifts(played: &[Played]) -> Vec<(&str, f64)> {
    played
        .iter()
        .filter_map(|op| match &op.operation {
            PulseOperation::ShiftClockPhase { phase_shift, .. } => {
                Some((op.clock.as_deref().unwrap(), *phase_shift))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_virtual_z_is_a_negative_shift_where_a_shift_moves_the_carrier_ahead() {
    let played = get_played(&ahead_config(), "rz(0.3) $0;\nrz(0.3) $1;", true);

    let got: IndexMap<&str, f64> = shifts(&played).into_iter().collect();
    assert_eq!(got.len(), 2);
    approx(got["q12.01"], -0.3f64.to_degrees());
    approx(got["q13.01"], 0.3f64.to_degrees());
}

#[test]
fn a_cal_blocks_shifts_are_negated_where_they_move_the_carrier_ahead() {
    let block = "cal {\n    shift_phase(q12_drive, 0.5);\n    set_phase(q12_drive, 0.25);\n    \
                 shift_phase(q12_readout, 0.5);\n}";

    let played = get_played(&ahead_config(), block, true);

    // a set_phase is the shift that brings the frame to it from where it was shifted
    let got = shifts(&played);
    let clocks: Vec<&str> = got.iter().map(|(clock, _)| *clock).collect();
    assert_eq!(clocks, ["q12.01", "q12.ro", "q12.01"]);
    let expected = [
        -0.5f64.to_degrees(),
        0.5f64.to_degrees(),
        0.25f64.to_degrees(),
    ];
    for ((_, shift), expected) in got.iter().zip(expected) {
        approx(*shift, expected);
    }
}

#[test]
fn a_published_defcal_replaces_its_gate() {
    let config = gate_level_config();
    let (_, defcals) = get_pulse_calibration(&config, None).unwrap();
    let programs: Vec<&str> = defcals.iter().map(|d| d.program.as_str()).collect();
    let body = format!(
        "defcalgrammar \"openpulse\";\n{}\nx $1;\ncz $0, $1;",
        programs.join("\n")
    );
    let circuit = QasmCircuit::new("t", get_qasm(&body, 0), None);

    let got = read_circuit(&circuit, &config).unwrap();

    assert!(got.needs.is_empty());
    assert!(!got.pulses.unwrap().operations.is_empty());
}
