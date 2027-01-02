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

//! What an upload refuses, and what the workers make of the circuits

use std::collections::BTreeMap;
use std::sync::Arc;

use qrace_runner::libs::config;
use qrace_runner::libs::results;
use qrace_runner::services::devices;
use qrace_runner::services::jobs::{Job, JobStatus, Memory};
use serde_json::{Value, json};

use crate::utils::cloud::fixture;
use crate::utils::runner::*;
use crate::utils::workers::*;

const SYSTEM: usize = 0;
const SIM_2Q: usize = 2;

/// Uploads a job of the circuits as a user, its project letting it be pulse-level or not
async fn upload(api: &TestApi, params: Value, is_pulse_allowed: bool) -> Response {
    api.publish().await;
    send(api, params, is_pulse_allowed).await
}

/// As [`upload`], to a device a worker has published
async fn send(api: &TestApi, params: Value, is_pulse_allowed: bool) -> Response {
    let user = api.new_user().await;
    let job_id = uuid4();
    let body = json!({
        "user_id": user, "job_id": job_id, "is_pulse_allowed": is_pulse_allowed
    });
    let response = api.json("/token", &cloud_user(&user), &body).await;
    let token = decrypt_token(response.json()["access_token"].as_str().unwrap());
    let job = json!({"job_id": job_id, "params": params}).to_string();
    api.upload(&token, &job, "").await
}

/// The params of a job of the circuits, discriminated
fn params(circuits: &[Value]) -> Value {
    json!({"circuits": circuits, "shots": 20, "meas_level": 2, "meas_return": "single"})
}

/// Asserts that the device keeps no job
async fn assert_nothing_stored(api: &TestApi) {
    assert!(
        api.jobs()
            .find(None, None, 0, None)
            .await
            .unwrap()
            .is_empty()
    );
}

/// The answer to a circuit that is refused
fn refusal(message: &str, index: usize, line: Option<u32>, column: Option<u32>) -> Value {
    json!({"detail": {
        "message": message, "circuit_index": index, "line": line, "column": column
    }})
}

#[tokio::test]
async fn a_circuit_that_does_not_fit_the_device_is_refused_at_upload() {
    let fine = circuit("fine", "cz $0, $1;\nc[0] = measure $0;", 1);
    for (body, message, column) in [
        (
            "x $3;\nc[0] = measure $0;",
            "circuit bad has 4 qubits, but the device has 3",
            2,
        ),
        (
            "cz $1, $2;\nc[0] = measure $1;",
            "qubits q13 and q14 have no coupler",
            0,
        ),
    ] {
        let api = TestApi::of(SYSTEM).await;

        let circuits = [fine.clone(), circuit("bad", body, 1)];
        let response = upload(&api, params(&circuits), false).await;

        let refused = refusal(message, 1, Some(4), Some(column));
        assert_eq!(response.both(), (422, refused));
        assert_nothing_stored(&api).await;
    }
}

#[tokio::test]
async fn a_check_tells_what_is_wrong_with_each_circuit_and_makes_no_job() {
    let api = TestApi::of(SYSTEM).await;
    api.publish().await;
    let user = api.new_user().await;
    let circuits = [
        circuit("fine", "x $0;\nc[0] = measure $0;", 1),
        circuit("broken", "h $0\nx $0;\nc[0] = measure $0;", 1),
        circuit("wide", "x $3;\nc[0] = measure $0;", 1),
    ];

    let faulty = json!({"params": params(&circuits)});
    let faulty = api.json("/jobs/check", &cloud_user(&user), &faulty).await;
    let fine = json!({"params": params(&circuits[..1])});
    let fine = api.json("/jobs/check", &cloud_user(&user), &fine).await;

    let syntax = "circuit broken is not valid OpenQASM 3: \
                  line 5, column 0: expected ';' after a gate, found 'x'";
    let width = "circuit wide has 4 qubits, but the device has 3";
    let faults = [
        refusal(syntax, 1, Some(5), Some(0))["detail"].clone(),
        refusal(width, 2, Some(4), Some(2))["detail"].clone(),
    ];
    assert_eq!(faulty.both(), (200, json!({"faults": faults})));
    assert_eq!(fine.both(), (200, json!({"faults": []})));
    assert_nothing_stored(&api).await;
}

#[tokio::test]
async fn a_check_says_in_which_file_that_a_circuit_includes_a_mistake_is() {
    let api = TestApi::of(SYSTEM).await;
    api.publish().await;
    let user = api.new_user().await;
    let mut circuits = Vec::new();
    for gates in ["gate flip a {\n  y2 a;\n}", "gate flip a { x a }"] {
        let body = "include \"gates.qasm\";\nflip $0;\nc[0] = measure $0;";
        let mut circuit = circuit("flipped", body, 1);
        circuit["includes"] = json!({"gates.qasm": gates});
        circuits.push(circuit);
    }

    let body = json!({"params": params(&circuits)});
    let checked = api.json("/jobs/check", &cloud_user(&user), &body).await;

    let unknown = "in 'gates.qasm', line 2, column 3: there is no gate named 'y2'";
    let syntax = "in 'gates.qasm', line 1, column 19: expected ';' after a gate, found '}'";
    let faults = [
        refusal(unknown, 0, Some(4), Some(0))["detail"].clone(),
        refusal(syntax, 1, Some(4), Some(0))["detail"].clone(),
    ];
    assert_eq!(checked.both(), (200, json!({"faults": faults})));
}

#[tokio::test]
async fn a_check_refuses_files_that_are_included_again_and_again() {
    let api = TestApi::of(SYSTEM).await;
    api.publish().await;
    let user = api.new_user().await;
    let includes: BTreeMap<_, _> = (0..40)
        .map(|index| {
            let next = format!("include \"{}.qasm\";\n", index + 1);
            (format!("{index}.qasm"), next.repeat(2))
        })
        .chain([("40.qasm".to_owned(), String::new())])
        .collect();
    let mut circuit = circuit("bomb", "include \"0.qasm\";", 1);
    circuit["includes"] = json!(includes);

    let body = json!({"params": params(&[circuit])});
    let checked = api.json("/jobs/check", &cloud_user(&user), &body).await;

    let message = checked.json()["faults"][0]["message"].to_string();
    assert!(
        message.contains("more than 100 times together"),
        "{message}"
    );
    assert!(!message.contains("not valid"), "{message}");
}

#[tokio::test]
async fn a_check_refuses_what_an_upload_does_of_pulses() {
    let api = TestApi::of(SYSTEM).await;
    api.publish().await;
    let user = api.new_user().await;
    let mut messages = Vec::new();
    for (amplitude, is_pulse_allowed) in [(0.1, false), (0.9, true), (0.1, true)] {
        let circuits = params(&[pulse_circuit(amplitude)]);
        let file = json!({"params": circuits, "is_pulse_allowed": is_pulse_allowed});
        let response = api.json("/jobs/check", &cloud_user(&user), &file).await;
        let fault = &response.json()["faults"][0];
        assert_eq!(fault["circuit_index"], Value::Null);
        messages.push(fault["message"].clone());
    }

    let project = "the job's project, or the laboratory of the device, allows no pulses";
    let limit = "the amplitude of a waveform on q12_drive, 0.9, is beyond the device's \
                 limit of 0.8";
    assert_eq!(messages, [json!(project), json!(limit), Value::Null]);
}

#[tokio::test]
async fn a_cloud_sends_no_pulses_if_the_laboratory_does_not_let_it() {
    let refusal = [("IS_CLOUD_PULSE_ALLOWED", "false".to_owned())];
    let api = TestApi::with(SYSTEM, |_| refusal.to_vec()).await;
    api.publish().await;
    let user = api.new_user().await;
    let circuits = params(&[pulse_circuit(0.1)]);

    let file = json!({"params": circuits, "is_pulse_allowed": true});
    let check = api.json("/jobs/check", &cloud_user(&user), &file).await;
    let uploaded = upload(&api, circuits, true).await;

    let message = "the job's project, or the laboratory of the device, allows no pulses";
    assert_eq!(check.json()["faults"][0]["message"], message);
    assert_eq!(uploaded.both(), (403, json!({"detail": message})));
}

#[tokio::test]
async fn a_check_is_refused_to_a_stranger_without_circuits_and_while_the_device_is_off() {
    let api = TestApi::of(SYSTEM).await;
    api.publish().await;
    let user = api.new_user().await;
    let circuits = params(&[circuit("fine", "c[0] = measure $0;", 1)]);
    let file = json!({"params": circuits});

    let stranger = api.anonymous("POST", "/jobs/check").await;
    let empty = api
        .json("/jobs/check", &cloud_user(&user), &json!({}))
        .await;
    api.switch_off().await;
    let off = api.json("/jobs/check", &cloud_user(&user), &file).await;

    assert_eq!(stranger.status, 401);
    assert_eq!(empty.status, 400);
    let detail = empty.detail().as_str().unwrap().to_owned();
    assert!(detail.starts_with("Invalid file: 1 validation error for CheckFile\nparams"));
    assert_eq!(off.status, 503);
}

#[tokio::test]
async fn a_register_that_is_declared_twice_is_refused_as_that_and_not_for_its_qubits() {
    let api = TestApi::of(SIM_2Q).await;
    for (body, name, line, column) in [
        ("qubit[2] q;\nqubit[2] q;\nc[0] = measure q[0];", "q", 5, 9),
        ("qubit c;\nx c;", "c", 4, 6),
        ("bit[100000000] c;\nc[0] = measure $0;", "c", 4, 15),
    ] {
        let response = upload(&api, params(&[circuit("twice", body, 1)]), false).await;

        let message = format!("'{name}' is declared already");
        let refused = refusal(&message, 0, Some(line), Some(column));
        assert_eq!(response.both(), (422, refused), "{body}");
    }
    assert_nothing_stored(&api).await;
}

#[tokio::test]
async fn a_huge_register_is_refused_at_upload_without_being_made() {
    let qubits = "circuit huge has 100000000 qubits, but the device has 3";
    let clbits = "circuit huge has 100000001 classical bits, but the device takes at most 1024";
    for (body, message, place) in [
        (
            "qubit[100000000] q;\nc[0] = measure q[0];",
            qubits,
            Some((4, 0)),
        ),
        (
            "qreg q[100000000];\nc[0] = measure q[0];",
            qubits,
            Some((4, 0)),
        ),
        (
            "x $99999999;\nbarrier;\nc[0] = measure $0;",
            qubits,
            Some((4, 2)),
        ),
        ("bit[100000000] d;\nc[0] = measure $0;", clbits, None),
        ("creg d[100000000];\nc[0] = measure $0;", clbits, None),
    ] {
        let api = TestApi::of(SYSTEM).await;

        let response = upload(&api, params(&[circuit("huge", body, 1)]), false).await;

        let (line, column) = place.unzip();
        let refused = refusal(message, 0, line, column);
        assert_eq!(response.both(), (422, refused));
        assert_nothing_stored(&api).await;
    }
}

#[tokio::test]
async fn a_circuit_of_more_clbits_than_the_device_takes_is_refused_at_upload() {
    for (device, body, message) in [
        (
            SYSTEM,
            "bit[1024] d;\nc[0] = measure $0;",
            "circuit wide has 1025 classical bits, but the device takes at most 1024",
        ),
        (
            SIM_2Q,
            "bit[8] d;\nc[0] = measure $0;",
            "circuit wide has 9 classical bits, but the device takes at most 8",
        ),
    ] {
        let api = TestApi::of(device).await;

        let response = upload(&api, params(&[circuit("wide", body, 1)]), false).await;

        assert_eq!(response.status, 422);
        assert_eq!(response.detail()["message"], message);
        assert_nothing_stored(&api).await;
    }
}

#[tokio::test]
async fn a_circuit_of_as_many_clbits_as_the_device_takes_is_taken() {
    for (device, num_clbits) in [(SYSTEM, 1024), (SIM_2Q, 8)] {
        let api = TestApi::of(device).await;

        let circuits = [circuit("full", "c[0] = measure $0;", num_clbits)];
        let response = upload(&api, params(&circuits), false).await;

        assert_eq!(response.status, 200, "{}", response.json());
    }
}

#[tokio::test]
async fn a_syntax_error_is_refused_at_upload_saying_where_it_is() {
    let api = TestApi::of(SYSTEM).await;

    let broken = circuit("broken", "h $0\nx $0;\nc[0] = measure $0;", 1);
    let response = upload(&api, params(&[broken]), false).await;

    let message = "circuit broken is not valid OpenQASM 3: \
                   line 5, column 0: expected ';' after a gate, found 'x'";
    assert_eq!(
        response.both(),
        (422, refusal(message, 0, Some(5), Some(0)))
    );
    assert_nothing_stored(&api).await;
}

#[tokio::test]
async fn a_circuit_that_does_not_translate_is_refused_at_upload_with_the_reason() {
    let fine = circuit("fine", "x $0;\nc[0] = measure $0;", 1);
    let api = TestApi::of(SYSTEM).await;
    for (body, message, line, column) in [
        (
            "rx $0;\nc[0] = measure $0;",
            "gate rx takes 1 parameter and 1 qubit, but got 0 parameters",
            4,
            0,
        ),
        (
            "cx $0;\nc[0] = measure $0;",
            "gate cx takes 0 parameters and 2 qubits, but got 1 qubit",
            4,
            0,
        ),
        (
            "U(0.1, 0.2) $0;\nc[0] = measure $0;",
            "gate U takes 3 parameters and 1 qubit, but got 2 parameters",
            4,
            0,
        ),
        (
            "c[0] = measure $0;\nif (c[0]) { x $0; }",
            "qrace-control refuses the circuit: an 'if' on 'c[0]' needs the measurement to \
             be thresholded into a 0 or a 1, and this device integrates every \
             measurement: its 'program_rules.acquisitions' is 'numbered'",
            5,
            4,
        ),
        (
            "rx(1/0) $0;\nc[0] = measure $0;",
            "gate rx has a parameter that cannot be computed: division by zero",
            4,
            3,
        ),
        (
            "rz(10**400) $0;\nc[0] = measure $0;",
            "gate rz has a parameter that cannot be computed: overflow",
            4,
            3,
        ),
        (
            "ry(log(0)) $0;\nc[0] = measure $0;",
            "gate ry has a parameter that cannot be computed: math domain error",
            4,
            3,
        ),
        (
            "qubit[1/0] q;\nc[0] = measure $0;",
            "an expression cannot be computed: division by zero",
            4,
            5,
        ),
        (
            "qubit[-2] q;\nc[0] = measure $0;",
            "a register's size must be a whole number, not -2",
            4,
            5,
        ),
        (
            "bit[2.5] d;\nc[0] = measure $0;",
            "a register's size must be a whole number, not 2.5",
            4,
            3,
        ),
    ] {
        let circuits = [fine.clone(), circuit("bad", body, 1)];
        let response = upload(&api, params(&circuits), false).await;

        let refused = refusal(message, 1, Some(line), Some(column));
        assert_eq!(response.both(), (422, refused), "{body}");
    }
    assert_nothing_stored(&api).await;
}

#[tokio::test]
async fn a_circuit_whose_num_clbits_differs_from_its_qasm_is_refused_at_upload() {
    let api = TestApi::of(SYSTEM).await;
    let mut x = circuit("x", "x $0;\nc[0] = measure $0;", 1);
    x["num_clbits"] = json!(2);

    let response = upload(&api, params(&[x]), false).await;

    assert_eq!(response.status, 422);
    let message = "circuit x declares 2 classical bits, but its OpenQASM has 1";
    assert_eq!(response.detail()["message"], message);
    assert_nothing_stored(&api).await;
}

#[tokio::test]
async fn invalid_circuit_job_is_refused_at_upload() {
    let api = TestApi::of(SYSTEM).await;
    let x = circuit("x", "x $0;", 0);
    for params in [
        json!({"circuits": [], "shots": 10}),
        json!({"circuits": [x], "shots": 10, "meas_level": 3}),
        json!({"circuits": [x], "shots": 10, "meas_level": 0, "meas_return": "single"}),
        json!({"circuits": [x], "shots": 0}),
        json!({"circuits": [x], "shots": 10, "qobj": {}}),
    ] {
        let response = upload(&api, params, false).await;

        assert_eq!(response.status, 400);
        assert!(
            response
                .detail()
                .as_str()
                .unwrap()
                .starts_with("Invalid file: ")
        );
    }
}

#[tokio::test]
async fn qobj_job_of_an_old_sdk_is_refused_at_upload() {
    let api = TestApi::of(SYSTEM).await;
    let qobj = json!({"qobj_id": "q", "header": {}, "config": {"shots": 10}, "experiments": []});

    let response = upload(&api, json!({"qobj": qobj}), false).await;

    assert_eq!(response.status, 400);
    let message = "the runner takes OpenQASM 3 circuits only, not a qobj; \
                   write them with qrace";
    assert!(response.detail().as_str().unwrap().contains(message));
    assert_nothing_stored(&api).await;
}

/// A circuit that plays a pulse of the amplitude on q12's drive, then measures
fn pulse_circuit(amplitude: f64) -> Value {
    let body = format!(
        "defcalgrammar \"openpulse\";\n\
         cal {{ play(q12_drive, constant({amplitude}, 40ns)); }}\nc[0] = measure $0;"
    );
    circuit("pulses", &body, 1)
}

/// The simulators set no pulse limits, as they run no pulses
#[tokio::test]
async fn a_device_without_pulse_limits_refuses_a_pulse_level_job_at_upload() {
    let api = TestApi::of(SIM_2Q).await;

    let response = upload(&api, params(&[pulse_circuit(0.1)]), true).await;

    let detail = "the device takes no pulse-level jobs: its operators have set no pulse limits";
    assert_eq!(response.both(), (400, json!({"detail": detail})));
}

#[tokio::test]
async fn a_pulse_level_job_its_project_may_not_send_is_refused_at_upload() {
    let api = TestApi::of(SYSTEM).await;

    let response = upload(&api, params(&[pulse_circuit(0.1)]), false).await;

    let detail = "the job's project, or the laboratory of the device, allows no pulses";
    assert_eq!(response.both(), (403, json!({"detail": detail})));
    assert_nothing_stored(&api).await;
}

#[tokio::test]
async fn a_pulse_level_job_beyond_the_limits_is_refused_at_upload() {
    let api = TestApi::of(SYSTEM).await;

    let response = upload(&api, params(&[pulse_circuit(0.9)]), true).await;

    let detail = "the amplitude of a waveform on q12_drive, 0.9, is beyond the device's \
                  limit of 0.8";
    assert_eq!(response.both(), (400, json!({"detail": detail})));
}

/// Its Python test stubs the calibrated frequencies out; libs::circuits's own tests cover the
/// frame the calibration leaves out
#[tokio::test]
#[ignore = "needs the calibrated frequencies stubbed, as the tests in libs/circuits do"]
async fn a_pulse_level_job_on_a_frame_not_calibrated_is_refused_at_upload() {}

const SIM_1Q: usize = 1;
const SHOTS: u64 = 20;
const SIMULATED_SHOTS: u64 = 100;

/// The test seed, its qubits' frequencies reachable on the dummy clusters and its first
/// coupler calibrated
fn gate_level_seed(folder: &std::path::Path) -> Vec<(&'static str, String)> {
    let text = std::fs::read_to_string(fixture("dummy_system.seed.toml")).unwrap();
    let mut seed: toml::Table = text.parse().unwrap();
    let calibration = seed["calibration_config"].as_table_mut().unwrap();
    for (section, frequencies) in [
        ("qubit", [("q13", 5.2e9), ("q14", 4.7e9)]),
        ("readout_resonator", [("q13", 7.2e9), ("q14", 7.1e9)]),
    ] {
        for element in calibration[section].as_array_mut().unwrap() {
            let element = element.as_table_mut().unwrap();
            for (id, frequency) in frequencies {
                if element["id"].as_str() == Some(id) {
                    element.insert("frequency".to_owned(), frequency.into());
                }
            }
        }
    }
    let coupler = calibration["coupler"][0].as_table_mut().unwrap();
    for (key, value) in [
        ("frequency", 4.0e9),
        ("cz_pulse_amplitude", 0.1),
        ("cz_pulse_duration_before", 8e-9),
        ("cz_pulse_duration_rise", 24e-9),
        ("cz_pulse_duration_constant", 200e-9),
    ] {
        coupler.insert(key.to_owned(), value.into());
    }
    let file = folder.join("gate_level.seed.toml");
    std::fs::write(&file, seed.to_string()).unwrap();
    vec![("CALIBRATION_SEED", file.display().to_string())]
}

/// An IQ point on the real axis that the test seed's discriminator of the transmon
/// classifies as the state
fn iq_point(transmon: &str, state: u8) -> f64 {
    let text = std::fs::read_to_string(fixture("dummy_system.seed.toml")).unwrap();
    let seed: toml::Table = text.parse().unwrap();
    let lda = &seed["calibration_config"]["discriminators"]["lda"][transmon];
    let number = |key: &str| {
        let value = &lda[key];
        value
            .as_float()
            .or_else(|| value.as_integer().map(|value| value as f64))
            .unwrap()
    };
    let margin = if state == 1 { 1.0 } else { -1.0 };
    (margin - number("intercept")) / number("coef_0")
}

/// Makes the results of each channel those of its transmon in state 1, if excited, else 0
fn acquire_states(worker: &mut TestWorker, excited: &'static [&'static str]) {
    worker.dispatcher.devices[0].read_results = Arc::new(move |path| {
        let mut job = results::read_job(path)?;
        for (dataset, readout) in job.results.values_mut().zip(&job.readouts) {
            for (channel, measurement) in readout.measurements.iter().enumerate() {
                let name = format!("q{:02}", measurement.qubit_id);
                let state = u8::from(excited.contains(&name.as_str()));
                let point = num_complex::Complex64::new(iq_point(&name, state), 0.0);
                let channel = u32::try_from(channel).unwrap();
                let acquisitions = dataset.get_mut(&channel).unwrap();
                let shots = acquisitions.get_values().len();
                *acquisitions = results::Acquisitions::PerShot(vec![point; shots]);
            }
        }
        Ok(job)
    });
}

/// A device with its API and its worker
struct Run {
    api: TestApi,
    worker: TestWorker,
}

impl Run {
    /// The run of the device of the index
    async fn on(device: usize) -> Self {
        let api = if device == SYSTEM {
            TestApi::with(device, gate_level_seed).await
        } else {
            TestApi::of(device).await
        };
        let worker = TestWorker::start(&api).await;
        Self { api, worker }
    }

    /// Uploads the job and runs it until it is done
    async fn job(&mut self, params: Value, is_pulse_allowed: bool) -> Job {
        let response = send(&self.api, params, is_pulse_allowed).await;
        assert_eq!(response.status, 200, "{}", response.json());
        self.worker.run().await;
        let mut jobs = stored_jobs(&self.api.jobs()).await;
        assert_eq!(jobs.len(), 1);
        jobs.remove(0)
    }
}

/// The params of a job of the circuits
fn job_params(circuits: &[Value], shots: u64, meas_level: u8, meas_return: &str) -> Value {
    json!({
        "circuits": circuits, "shots": shots,
        "meas_level": meas_level, "meas_return": meas_return
    })
}

/// The bit strings of the job's shots, which must have succeeded
fn hex(job: &Job) -> Vec<Vec<String>> {
    assert_eq!(
        job.status,
        JobStatus::Successful,
        "{:?}",
        job.failure_reason
    );
    match &job.result.as_ref().unwrap().memory {
        Memory::Hex(shots) => shots.clone(),
        memory => panic!("not hex: {memory:?}"),
    }
}

/// The IQ points of the job's shots, which must have succeeded
fn iq(job: &Job) -> Vec<Vec<Vec<Vec<f64>>>> {
    assert_eq!(
        job.status,
        JobStatus::Successful,
        "{:?}",
        job.failure_reason
    );
    match &job.result.as_ref().unwrap().memory {
        Memory::Iq(points) => points.clone(),
        memory => panic!("not IQ points: {memory:?}"),
    }
}

/// The same value for every shot
fn shots_of(value: &str, shots: u64) -> Vec<String> {
    vec![value.to_owned(); usize::try_from(shots).unwrap()]
}

#[tokio::test]
async fn discriminated_memory_is_in_clbit_order() {
    let x = "x $0;\nc[0] = measure $0;";
    let cases: [(Vec<Value>, &'static [&'static str], Vec<&str>); 5] = [
        (vec![circuit("x", x, 1)], &["q12"], vec!["0x1"]),
        (
            vec![circuit("partial", "x $1;\nc[0] = measure $1;", 2)],
            &["q13"],
            vec!["0x1"],
        ),
        (
            vec![circuit(
                "permuted",
                "x $0;\nc[1] = measure $0;\nc[0] = measure $1;",
                2,
            )],
            &["q12"],
            vec!["0x2"],
        ),
        (
            vec![
                circuit("first", x, 1),
                circuit("second", "c[1] = measure $1;", 2),
            ],
            &["q12"],
            vec!["0x1", "0x0"],
        ),
        (
            vec![circuit(
                "bell",
                "h $0;\ncx $0, $1;\nc[0] = measure $0;\nc[1] = measure $1;",
                2,
            )],
            &["q12", "q13"],
            vec!["0x3"],
        ),
    ];
    for (circuits, excited, expected) in cases {
        let mut run = Run::on(SYSTEM).await;
        acquire_states(&mut run.worker, excited);
        let job = run
            .job(job_params(&circuits, SHOTS, 2, "single"), false)
            .await;
        let expected: Vec<_> = expected.iter().map(|v| shots_of(v, SHOTS)).collect();
        assert_eq!(hex(&job), expected);
    }
}

/// The IQ memory expected of a circuit that measures q12, excited, into clbit 1 and q13
/// into clbit 0
fn swapped_points() -> Vec<Vec<f64>> {
    vec![vec![iq_point("q13", 0), 0.0], vec![iq_point("q12", 1), 0.0]]
}

const SWAPPED: &str = "x $0;\nc[1] = measure $0;\nc[0] = measure $1;";

#[tokio::test]
async fn iq_memory_of_each_shot_is_in_clbit_order() {
    let mut run = Run::on(SYSTEM).await;
    acquire_states(&mut run.worker, &["q12"]);
    let params = job_params(&[circuit("iq", SWAPPED, 2)], SHOTS, 1, "single");
    let job = run.job(params, false).await;
    let shots = vec![swapped_points(); usize::try_from(SHOTS).unwrap()];
    assert_eq!(iq(&job), vec![shots]);
}

#[tokio::test]
async fn result_says_how_the_job_ran() {
    for (meas_level, meas_return) in [(2, "single"), (1, "avg")] {
        let mut run = Run::on(SYSTEM).await;
        let circuits = [
            circuit("first", "x $0;\nc[0] = measure $0;", 1),
            circuit("second", "c[2] = measure $1;", 3),
        ];
        let params = job_params(&circuits, SHOTS, meas_level, meas_return);
        let job = run.job(params, false).await;
        let result = job.result.unwrap();
        assert_eq!(
            (
                result.shots,
                result.meas_level,
                result.meas_return.as_deref()
            ),
            (
                Some(i64::try_from(SHOTS).unwrap()),
                Some(i64::from(meas_level)),
                Some(meas_return)
            )
        );
        let circuits: Vec<_> = result
            .circuits
            .unwrap()
            .into_iter()
            .map(|c| (c.name, c.num_clbits))
            .collect();
        assert_eq!(
            circuits,
            [("first".to_owned(), 1), ("second".to_owned(), 3)]
        );
    }
}

#[tokio::test]
async fn raw_memory_is_the_trace_of_each_clbit() {
    let mut run = Run::on(SYSTEM).await;
    let circuits = [circuit("raw", SWAPPED, 2)];
    let params = json!({"circuits": circuits, "shots": SHOTS, "meas_level": 0});
    let job = run.job(params, false).await;
    let result = job.result.as_ref().unwrap();
    assert_eq!(result.meas_level, Some(0));
    assert_eq!(result.meas_return.as_deref(), Some("avg"));
    let experiments = iq(&job);
    let [traces] = &experiments[..] else {
        panic!("one circuit has {} results", experiments.len());
    };
    assert_eq!(traces.len(), 2);
    assert!(traces.iter().all(|trace| trace.len() > 100));
}

#[tokio::test]
async fn averaged_iq_memory_has_one_point_per_clbit() {
    let mut run = Run::on(SYSTEM).await;
    acquire_states(&mut run.worker, &["q12"]);
    let params = job_params(&[circuit("avg", SWAPPED, 2)], SHOTS, 1, "avg");
    let job = run.job(params, false).await;
    assert_eq!(iq(&job), vec![vec![swapped_points()]]);
}

#[tokio::test]
async fn a_circuit_without_num_clbits_has_those_its_qasm_declares() {
    let mut run = Run::on(SYSTEM).await;
    acquire_states(&mut run.worker, &["q12"]);
    let mut x = circuit("x", "x $0;\nc[1] = measure $0;", 2);
    x.as_object_mut().unwrap().remove("num_clbits");
    let job = run.job(job_params(&[x], SHOTS, 2, "single"), false).await;
    assert_eq!(hex(&job), vec![shots_of("0x2", SHOTS)]);
    let circuits = job.result.unwrap().circuits.unwrap();
    assert_eq!(
        (circuits[0].name.as_str(), circuits[0].num_clbits),
        ("x", 2)
    );
}

#[tokio::test]
async fn a_circuit_runs_with_the_files_it_includes() {
    let mut run = Run::on(SYSTEM).await;
    acquire_states(&mut run.worker, &["q12"]);
    let body = "include \"gates.qasm\";\nflip $0;\nc[1] = measure $0;";
    let mut flipped = circuit("flipped", body, 2);
    flipped["includes"] = json!({"gates.qasm": "OPENQASM 3.0;\ngate flip a { x a; }\n"});

    let job = run
        .job(job_params(&[flipped], SHOTS, 2, "single"), false)
        .await;

    assert_eq!(hex(&job), vec![shots_of("0x2", SHOTS)]);
}

#[tokio::test]
async fn circuit_that_measures_nothing_fails_its_job() {
    let mut run = Run::on(SYSTEM).await;
    let circuits = [
        circuit("idle", "x $0;", 0),
        circuit("measured", "x $0;\nc[0] = measure $0;", 1),
    ];
    let job = run
        .job(job_params(&circuits, SHOTS, 2, "single"), false)
        .await;
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(
        job.failure_reason.as_deref(),
        Some("circuits idle measure no qubit")
    );
}

/// The share of the shots that read the state
fn share_of(shots: &[String], state: &str) -> f64 {
    shots.iter().filter(|shot| *shot == state).count() as f64 / shots.len() as f64
}

#[tokio::test]
async fn simulated_memory_is_in_clbit_order() {
    let bell = "rz(-pi/2) $0;\nrx(-pi/2) $0;\nrz(-pi/2) $0;\nrz(-pi/2) $1;\n\
                rx(-pi/2) $1;\nrz(-pi/2) $1;\ncz $0, $1;\nrz(-pi/2) $1;\n\
                rx(-pi/2) $1;\nrz(-pi/2) $1;\nc[0] = measure $0;\nc[1] = measure $1;";
    // the circuits, and the share of each's shots expected in each state, at least
    type Shares = Vec<Vec<(&'static str, f64)>>;
    let cases: Vec<(Vec<Value>, Shares)> = vec![
        (
            vec![circuit("x", "x $0;\nc[0] = measure $0;", 1)],
            vec![vec![("0x1", 0.8)]],
        ),
        (
            vec![circuit("partial", "x $1;\nc[0] = measure $1;", 2)],
            vec![vec![("0x1", 0.8)]],
        ),
        (
            vec![circuit(
                "permuted",
                "x $0;\nc[1] = measure $0;\nc[0] = measure $1;",
                2,
            )],
            vec![vec![("0x2", 0.8)]],
        ),
        (
            vec![
                circuit("first", "c[0] = measure $0;", 1),
                circuit("second", "x $1;\nc[1] = measure $1;", 2),
            ],
            vec![vec![("0x0", 0.8)], vec![("0x2", 0.8)]],
        ),
        // a product state would read 01 and 10 as often as 00 and 11
        (
            vec![circuit("bell", bell, 2)],
            vec![vec![("0x0", 0.35), ("0x3", 0.35)]],
        ),
    ];
    for (circuits, expected) in cases {
        let mut run = Run::on(SIM_2Q).await;
        let params = job_params(&circuits, SIMULATED_SHOTS, 2, "single");
        let memory = hex(&run.job(params, false).await);
        assert_eq!(memory.len(), expected.len());
        for (shots, shares) in memory.iter().zip(expected) {
            for (state, share) in shares {
                assert!(share_of(shots, state) >= share, "{state}: {shots:?}");
            }
        }
    }
}

#[tokio::test]
async fn one_qubit_simulator_runs_an_x() {
    let mut run = Run::on(SIM_1Q).await;
    let x = circuit("x", "x $0;\nc[0] = measure $0;", 1);
    let params = job_params(&[x], SIMULATED_SHOTS, 2, "single");
    let memory = hex(&run.job(params, false).await);
    assert!(share_of(&memory[0], "0x1") >= 0.8, "{memory:?}");
}

#[tokio::test]
async fn simulated_iq_memory_is_in_clbit_order() {
    let mut run = Run::on(SIM_2Q).await;
    let params = job_params(&[circuit("iq", SWAPPED, 2)], SIMULATED_SHOTS, 1, "single");
    let memory = iq(&run.job(params, false).await);
    let [shots] = memory.as_slice() else {
        panic!("one circuit");
    };
    assert_eq!(shots.len(), usize::try_from(SIMULATED_SHOTS).unwrap());
    let parameters = devices::parameters::get(&run.api.db, "sim_2q")
        .await
        .unwrap()
        .unwrap();
    let calibration: config::device_parameters::DeviceCalibration =
        serde_json::from_str(&parameters.calibration_info).unwrap();
    let mut numbers: Vec<i64> = calibration
        .qubits
        .iter()
        .map(|qubit| qubit.id.expect("an ID"))
        .collect();
    numbers.sort_unstable();
    // clbit 0 holds qubit 1, left in 0; clbit 1 holds qubit 0, flipped to 1
    for (clbit, (number, is_one)) in [(numbers[1], false), (numbers[0], true)]
        .into_iter()
        .enumerate()
    {
        let points: Vec<num_complex::Complex64> = shots
            .iter()
            .map(|shot| num_complex::Complex64::new(shot[clbit][0], shot[clbit][1]))
            .collect();
        assert!(shots.iter().all(|shot| shot.len() == 2));
        let states = results::apply_linear_discriminator(&calibration, number, &points).unwrap();
        let mean = states.iter().map(|state| *state as f64).sum::<f64>() / states.len() as f64;
        if is_one {
            assert!(mean >= 0.8, "{mean}");
        } else {
            assert!(mean <= 0.2, "{mean}");
        }
    }
}

#[tokio::test]
async fn simulator_iq_memory_has_a_point_per_measured_clbit() {
    for (meas_return, expected_shots) in [("single", SHOTS), ("avg", 1)] {
        let mut run = Run::on(SIM_2Q).await;
        let body = "c[2] = measure $0;\nc[0] = measure $1;";
        let params = job_params(&[circuit("iq", body, 3)], SHOTS, 1, meas_return);
        let memory = iq(&run.job(params, false).await);
        assert_eq!(memory[0].len(), usize::try_from(expected_shots).unwrap());
        assert!(
            memory[0]
                .iter()
                .all(|shot| shot.len() == 2 && shot.iter().all(|point| point.len() == 2))
        );
    }
}

/// A circuit of the statements of a pulse-level program
fn pulse_program(name: &str, body: &str) -> Value {
    circuit(name, &format!("defcalgrammar \"openpulse\";\n{body}"), 1)
}

#[tokio::test]
async fn runs_a_gate_by_its_defcal() {
    let mut run = Run::on(SYSTEM).await;
    acquire_states(&mut run.worker, &["q12"]);
    let defcal = pulse_program(
        "defcal",
        "defcal x $0 { play(q12_drive, gaussian(0.3, 40ns, 10ns)); }\n\
         x $0;\nc[0] = measure $0;",
    );
    let job = run
        .job(job_params(&[defcal], SHOTS, 2, "single"), true)
        .await;
    assert_eq!(hex(&job), vec![shots_of("0x1", SHOTS)]);
}

#[tokio::test]
async fn captures_the_iq_point_of_each_shot_of_a_cal_block() {
    let mut run = Run::on(SYSTEM).await;
    let capture = pulse_program(
        "capture",
        "cal {\n    play(q12_readout, constant(0.2, 1us));\n    \
         c[0] = capture_v1(q12_readout, 800ns);\n}",
    );
    let job = run
        .job(job_params(&[capture], SHOTS, 1, "single"), true)
        .await;
    let memory = iq(&job);
    assert_eq!(memory[0].len(), usize::try_from(SHOTS).unwrap());
    assert!(
        memory[0]
            .iter()
            .all(|points| points.len() == 1 && points[0].len() == 2)
    );
}

#[tokio::test]
async fn a_pulse_level_job_of_a_frequency_below_0_is_beyond_the_limits() {
    let api = TestApi::with(SYSTEM, gate_level_seed).await;
    let negative = pulse_program(
        "pulses",
        "cal { set_frequency(q12_drive, -1.0); }\nc[0] = measure $0;",
    );
    let params = job_params(&[negative], SHOTS, 2, "single");
    let response = upload(&api, params, true).await;
    assert_eq!(response.status, 400, "{}", response.json());
    let detail = response.detail().as_str().unwrap().to_owned();
    assert!(
        detail.starts_with("moving q12_drive from its calibrated frequency, "),
        "{detail}"
    );
    assert!(detail.contains(" MHz, is beyond the device's limit of "));
    assert_nothing_stored(&api).await;
}

#[tokio::test]
async fn a_pulse_level_job_is_checked_again_before_it_runs() {
    let mut run = Run::on(SYSTEM).await;
    let pulses = pulse_program(
        "pulses",
        "cal { play(q12_drive, constant(0.1, 40ns)); }\nc[0] = measure $0;",
    );
    let response = send(&run.api, job_params(&[pulses], SHOTS, 2, "single"), true).await;
    assert_eq!(response.status, 200, "{}", response.json());
    // the file no longer the one checked, as one that came another way
    let jobs = stored_jobs(&run.api.jobs()).await;
    let file = run
        .worker
        .device()
        .settings
        .job_upload_pool()
        .join(&jobs[0].job_id);
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("q12_drive", "q99_drive")).unwrap();
    run.worker.run().await;
    let job = run.api.jobs().get_one(&jobs[0].job_id).await.unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(
        job.failure_reason.as_deref(),
        Some("frame q99_drive is not one of the device's")
    );
}
