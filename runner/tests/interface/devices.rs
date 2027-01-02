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

//! The routes of the device's properties and calibration

use chrono::Utc;
use qrace_runner::cli::worker::Dispatcher;
use qrace_runner::http::Api;
use qrace_runner::libs::circuits;
use qrace_runner::libs::scheduler::Scheduler;
use qrace_runner::services::recalibration;
use serde_json::{Value, json};

use crate::utils::cloud;
use crate::utils::runner::*;
use crate::utils::workers::*;

/// Loads what a heavy worker runs on, which publishes the device
async fn start_heavy_worker(api: &TestApi) -> TestWorker {
    TestWorker::start(api).await
}

/// A GET of one of the device's properties
async fn property(api: &TestApi, path: &str) -> Response {
    api.get(path, "").await
}

/// The names of the events
fn names(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .map(|event| event["name"].as_str().unwrap_or_default())
        .collect()
}

#[tokio::test]
async fn a_cloud_that_may_send_no_pulses_is_told_so() {
    let refusal = [("IS_CLOUD_PULSE_ALLOWED", "false".to_owned())];
    let api = TestApi::with(0, |_| refusal.to_vec()).await;

    let _worker = start_heavy_worker(&api).await;
    let kept = property(&api, "/static-properties").await.json();

    assert_eq!(api.cloud.sent_events()[0]["data"]["open_pulse"], false);
    // the laboratory's own clients may
    assert_eq!(kept["open_pulse"], true);
}

#[tokio::test]
async fn a_cloud_is_told_whether_its_users_may_calibrate() {
    for (settings, told) in [
        (vec![], Value::Null),
        (
            vec![("IS_CLOUD_CALIBRATION_ALLOWED", "true".to_owned())],
            Value::Bool(true),
        ),
    ] {
        let api = TestApi::with(0, |_| settings.clone()).await;

        let _worker = start_heavy_worker(&api).await;

        let device = &api.cloud.sent_events()[0]["data"];
        assert_eq!(device["is_calibration_allowed"], told);
    }
}

#[tokio::test]
async fn only_the_heavy_worker_publishes_the_device_and_its_calibration() {
    for device in 0..DEVICES.len() {
        let api = TestApi::of(device).await;
        assert_eq!(property(&api, "/static-properties").await.status, 404);
        assert!(api.cloud.sent_events().is_empty());

        let _worker = start_heavy_worker(&api).await;
        let static_properties = property(&api, "/static-properties").await.json();
        let dynamic_properties = property(&api, "/dynamic-properties").await.json();

        let sent = api.cloud.sent_events();
        assert_eq!(names(&sent[..2]), ["initialized", "recalibrated"]);
        assert_eq!(sent[0]["data"], static_properties);
        assert_eq!(static_properties["job_days"], 14);
        assert_eq!(sent[1]["data"], dynamic_properties);
    }
}

/// The name, kind and qubits of a frame
fn frame(value: &Value) -> (String, String, Value) {
    let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
    (text("name"), text("kind"), value["qubits"].clone())
}

#[tokio::test]
async fn the_heavy_worker_publishes_the_frames_and_defcals_of_pulse_level_jobs() {
    for (device, (name, ..)) in DEVICES.iter().enumerate() {
        let api = TestApi::of(device).await;
        let _worker = start_heavy_worker(&api).await;
        let sent = api.cloud.sent_events();
        let calibration = &sent
            .iter()
            .find(|event| event["name"] == "recalibrated")
            .expect("a calibration")["data"];
        if *name != "system_test" {
            // the simulators take no pulse-level jobs
            assert_eq!(calibration["frames"], Value::Null);
            assert_eq!(calibration["defcals"], Value::Null);
            continue;
        }
        let frames: Vec<_> = calibration["frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(frame)
            .collect();
        let expected: Vec<_> = (0..3)
            .flat_map(|qubit| {
                ["drive", "readout"].map(|kind| {
                    let name = format!("q{}_{kind}", qubit + 12);
                    (name, kind.to_owned(), json!([qubit]))
                })
            })
            .collect();
        assert_eq!(frames, expected);
        let defcals = calibration["defcals"].as_array().unwrap();
        let gates: Vec<_> = defcals
            .iter()
            .map(|defcal| (defcal["gate"].clone(), defcal["qubits"].clone()))
            .collect();
        let mut expected: Vec<(Value, Value)> = (0..3)
            .flat_map(|qubit| ["x", "sx", "rz"].map(|gate| (json!(gate), json!([qubit]))))
            .collect();
        for pair in [[0, 1], [1, 0], [0, 2], [2, 0]] {
            expected.push((json!("cz"), json!(pair)));
        }
        assert_eq!(gates, expected);
        let frames = calibration["frames"].as_array().unwrap();
        assert!(
            frames
                .iter()
                .all(|frame| frame["frequency"].as_f64() > Some(0.0))
        );
        assert!(defcals.iter().all(|defcal| {
            defcal["program"]
                .as_str()
                .is_some_and(|program| program.starts_with("defcal "))
        }));
    }
}

#[tokio::test]
async fn the_heavy_worker_starts_without_cloud_and_publishes_once_it_is_back() {
    let api = TestApi::start().await;
    api.cloud.set_unreachable(true).await;
    let pool = circuits::CircuitPool::new(1).unwrap();
    let (device, _) = resources(&api, &pool).await;
    api.cloud.set_unreachable(false).await;
    let mut light = Dispatcher::new(vec![device], false, true, pool);
    Scheduler::default()
        .run(&mut light, true, None)
        .await
        .unwrap();

    let sent = api.cloud.sent_events();
    assert_eq!(names(&sent)[..2], ["initialized", "recalibrated"]);
}

/// The calibration without the dates of its values
fn without_dates(mut calibration: Value) -> Value {
    let placeholder = json!("NOW-PLACEHOLDER");
    calibration["last_calibrated"] = placeholder.clone();
    for section in ["qubits", "couplers", "resonators"] {
        let Some(elements) = calibration[section].as_array_mut() else {
            continue;
        };
        for element in elements {
            for value in element.as_object_mut().unwrap().values_mut() {
                if let Some(value) = value.as_object_mut() {
                    value.insert("date".to_owned(), placeholder.clone());
                }
            }
        }
    }
    calibration
}

/// Whether the two are equal, numbers to the accuracy that reading them may differ in
fn is_close(got: &Value, expected: &Value) -> bool {
    match (got, expected) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_close(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| is_close(value, other)))
        }
        _ => got == expected,
    }
}

/// The expected values are of the executor's calibration, which the heavy worker publishes
#[tokio::test]
async fn get_dynamic_properties() {
    let expected = [
        "dynamic_properties.json",
        "dynamic_properties.simq1.json",
        "dynamic_properties.simq2.json",
    ];
    for (device, expected) in expected.iter().enumerate() {
        let api = TestApi::of(device).await;
        let _worker = start_heavy_worker(&api).await;
        let user = api.new_user().await;
        let response = api.get("/dynamic-properties", &user).await;
        assert_eq!(response.status, 200);
        let mut got = response.json();
        // what a device publishes for pulse-level jobs has its own test
        got.as_object_mut().unwrap().remove("frames");
        got.as_object_mut().unwrap().remove("defcals");
        let text = std::fs::read_to_string(cloud::fixture(expected)).unwrap();
        let expected: Value = serde_json::from_str(&text).unwrap();
        let got = without_dates(got);
        assert!(is_close(&got, &expected), "{got}\n{expected}");
    }
}

#[tokio::test]
async fn get_static_properties() {
    let fixtures = [
        "static_properties.json",
        "static_properties.simq1.json",
        "static_properties.simq2.json",
    ];
    for (device, fixture) in fixtures.into_iter().enumerate() {
        let api = TestApi::of(device).await;
        api.publish().await;
        let user = api.new_user().await;

        let response = api.get("/static-properties", &user).await;

        let expected = std::fs::read(cloud::fixture(fixture)).unwrap();
        let expected: Value = serde_json::from_slice(&expected).unwrap();
        assert_eq!(response.both(), (200, expected), "{fixture}");
    }
}

#[tokio::test]
async fn unauthenticated_get_static_props() {
    let api = TestApi::start().await;

    let response = api.anonymous("GET", "/static-properties").await;

    let expected = json!({"detail": "user not authenticated"});
    assert_eq!(response.both(), (401, expected));
}

#[tokio::test]
async fn unauthenticated_get_dynamic_props() {
    let api = TestApi::start().await;

    let response = api.anonymous("GET", "/dynamic-properties").await;

    let expected = json!({"detail": "user not authenticated"});
    assert_eq!(response.both(), (401, expected));
}

/// Whether a heavy worker of the device finds work in one pass
async fn has_heavy_work(api: &TestApi) -> bool {
    let pool = circuits::CircuitPool::new(1).unwrap();
    let (device, _) = resources(api, &pool).await;
    let mut dispatcher = Dispatcher::new(vec![device], true, false, pool);
    let mut scheduler = Scheduler::default();
    scheduler
        .run(&mut dispatcher, true, Some(1))
        .await
        .unwrap()
        .has_run
}

#[tokio::test]
async fn heavy_worker_waits_while_its_device_is_off() {
    let (switched_off, on) = (TestApi::start().await, TestApi::start().await);
    switched_off.admin("POST", "/switch/off").await;
    // the API cancels its own as it stops; each has one that is due
    for api in [&switched_off, &on] {
        recalibration::schedule(&api.db, &api.device, &uuid4(), Utc::now(), Some(60.0))
            .await
            .unwrap();
    }

    let has_run = (
        has_heavy_work(&switched_off).await,
        has_heavy_work(&on).await,
    );

    assert_eq!(has_run, (false, true));
}

/// A device restarted more often than its interval would otherwise never recalibrate
#[tokio::test]
async fn a_restarted_device_keeps_the_recalibration_it_had_scheduled() {
    let api = TestApi::start().await;
    let scheduled = || recalibration::next(&api.db, &api.device);
    let first = scheduled().await.unwrap().expect("a recalibration");
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

    Api::start(&api.devices).await.expect("the API again");

    let second = scheduled().await.unwrap().expect("a recalibration");
    assert_eq!(second.due_at, first.due_at);
}
