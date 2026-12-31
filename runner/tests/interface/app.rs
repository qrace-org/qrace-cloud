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

//! What every route does with the cloud's signed headers, request ids, errors and an offline
//! device; `test_errors_map_to_their_status_codes` is in src/http.rs

use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use chrono::Utc;
use qrace_runner::http::Api;
use qrace_runner::libs::cloud::{CloudClient, DeviceEvent, EventData, SwitchData, send_event};
use qrace_runner::services::recalibration;
use serde_json::json;

use crate::utils::cloud::private_key;
use crate::utils::runner::*;

/// Whether the text is a UUID of version 4
fn is_uuid4(text: &str) -> bool {
    uuid::Uuid::try_parse(text).is_ok_and(|id| id.get_version_num() == 4)
}

/// For qrace-runner start and load balancers, which have no signature of the cloud
#[tokio::test]
async fn health_answers_without_cloud_headers() {
    let api = TestApi::start().await;

    let response = api.anonymous("GET", "/health").await;

    assert_eq!(response.both(), (200, json!({"status": "ok"})));
}

#[tokio::test]
async fn invalid_headers_are_refused() {
    let api = TestApi::start().await;
    let valid = cloud_user("").headers("GET", "/bookings/config");
    let without = |name: &str| {
        let mut headers = valid.clone();
        headers.retain(|(header, _)| header != name);
        headers
    };
    let replaced = |name: &str, value: &str| {
        let mut headers = without(name);
        headers.push((name.to_owned(), value.to_owned()));
        headers
    };
    let cases = [
        Vec::new(),
        without("x-qrace-user-id"),
        without("x-qrace-request-id"),
        without("x-qrace-timestamp"),
        without("x-qrace-signature"),
        replaced("x-qrace-signature", "bm90IGEgc2lnbmF0dXJl"),
        replaced("x-qrace-user-id", "someone-else"),
    ];

    for headers in cases {
        let response = api.send("GET", "/bookings/config", &headers, "").await;

        let expected = json!({"detail": "user not authenticated"});
        assert_eq!(response.both(), (401, expected), "{headers:?}");
    }
}

/// So that no one between the cloud and the runner can turn on admin or move the headers
#[tokio::test]
async fn cloud_signature_covers_is_admin_method_and_path() {
    let api = TestApi::start().await;
    for signed in [
        "-{nonce}-{timestamp}",
        "|{nonce}|{timestamp}|True|GET|/recalibration/recipes",
        "|{nonce}|{timestamp}|True|POST|/recalibration/runs",
        "|{nonce}|{timestamp}||GET|/recalibration/runs",
    ] {
        let from = cloud_admin();
        let message = signed
            .replace("{nonce}", &from.request_id)
            .replace("{timestamp}", &from.timestamp);
        let mut headers = from.headers("GET", "/recalibration/runs");
        headers.retain(|(name, _)| name != "x-qrace-signature");
        headers.push(("x-qrace-signature".to_owned(), Cloud::sign(&message)));

        let response = api.send("GET", "/recalibration/runs", &headers, "").await;

        assert_eq!(response.status, 401, "{signed}");
    }
}

#[tokio::test]
async fn replayed_cloud_headers_of_a_failed_request() {
    let api = TestApi::start().await;
    let from = cloud_admin();
    let path = format!("/jobs/{}", uuid4());
    assert_eq!(api.cloud("GET", &path, &from).await.status, 404);

    let response = api.cloud("GET", &path, &from).await;

    let expected = json!({"detail": "user not authenticated"});
    assert_eq!(response.both(), (401, expected));
}

#[tokio::test]
async fn reused_cloud_nonce_is_refused() {
    let api = TestApi::start().await;
    let from = cloud_user("");
    api.cloud("GET", "/bookings/config", &from).await;

    assert_eq!(
        api.cloud("GET", "/bookings/config", &from).await.status,
        401
    );
}

#[tokio::test]
async fn cloud_timestamp_out_of_range_is_refused() {
    let api = TestApi::start().await;
    for seconds_from_now in [-NONCE_TTL - 10.0, 60.0] {
        let from = Cloud {
            timestamp: (now_seconds() + seconds_from_now).to_string(),
            ..cloud_user("")
        };

        assert_eq!(
            api.cloud("GET", "/bookings/config", &from).await.status,
            401
        );
    }
}

#[tokio::test]
async fn offline_device_refuses_the_routes_that_change_or_list_its_work() {
    let api = TestApi::start().await;
    let id = uuid4();
    let refused = [
        ("POST", "/bookings".to_owned()),
        ("PUT", format!("/bookings/{id}")),
        ("POST", format!("/bookings/{id}/cancel")),
        ("POST", "/jobs".to_owned()),
        ("GET", "/jobs".to_owned()),
        ("GET", format!("/jobs/{id}")),
        ("POST", format!("/jobs/{id}/cancel")),
        ("DELETE", format!("/jobs/{id}")),
        ("POST", "/recalibration/init".to_owned()),
        ("POST", "/recalibration/cancel".to_owned()),
        ("POST", "/switch/off".to_owned()),
    ];
    let answered = [
        ("POST", "/token".to_owned()),
        ("DELETE", format!("/users/{id}")),
        ("GET", "/bookings".to_owned()),
        ("GET", "/bookings/config".to_owned()),
        ("GET", "/static-properties".to_owned()),
        ("GET", "/dynamic-properties".to_owned()),
        ("GET", format!("/logfiles/{id}")),
        ("GET", "/recalibration/runs".to_owned()),
        ("POST", "/switch/on".to_owned()),
    ];
    api.switch_off().await;

    for (method, path) in refused {
        let response = api.admin(method, &path).await;

        assert_eq!(response.status, 503, "{method} {path}");
    }
    for (method, path) in answered {
        let response = api.admin(method, &path).await;

        assert_ne!(response.status, 503, "{method} {path}");
    }
}

/// X-Request-ID is the cloud's x-qrace-request-id, or a new one
#[tokio::test]
async fn every_response_carries_its_request_id() {
    let api = TestApi::start().await;
    let from = cloud_user("");

    let answered = api.cloud("GET", "/bookings/config", &from).await;
    let refused = api.anonymous("GET", "/bookings/config").await;
    let missing = api.anonymous("GET", "/no-such-route").await;

    assert_eq!(answered.header("x-request-id"), from.request_id);
    assert!(is_uuid4(refused.header("x-request-id")));
    assert!(is_uuid4(missing.header("x-request-id")));
}

/// Sorting by the model's relationship is what the Python backend fails at
#[tokio::test]
async fn unexpected_error_answers_500() {
    let api = TestApi::start().await;

    let response = api.get("/bookings?sort=user", "").await;

    assert_eq!(response.status, 500);
    assert_eq!(response.body, b"Internal Server Error");
    assert_eq!(response.header("x-request-id"), "");
}

// fewer threads than starts, as on a small machine: a start that waited for the lock on one
// of them would leave the holder none. The runtime runs on a thread of its own, so that
// such a hang fails the test once the minute is out rather than holding up the run.
#[test]
fn api_workers_start_a_device_one_at_a_time() {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("a runtime");
        let _ = sender.send(runtime.block_on(start_a_device_thrice()));
    });

    let (started, next_job_status) = match receiver.recv_timeout(Duration::from_secs(60)) {
        Ok(outcome) => outcome,
        Err(RecvTimeoutError::Timeout) => {
            panic!("the starts did not end within a minute: they wait for each other")
        }
        Err(RecvTimeoutError::Disconnected) => panic!("the starts panicked"),
    };
    assert_eq!(started, [true, true, true]);
    assert_eq!(next_job_status, "scheduled");
}

/// Starts the device three times at once: whether each started, and then the status of
/// its next recalibration
async fn start_a_device_thrice() -> (Vec<bool>, String) {
    let api = TestApi::start().await;
    let starts: Vec<_> = (0..3)
        .map(|_| {
            let devices = api.devices.clone();
            tokio::spawn(async move { Api::start(&devices).await.is_ok() })
        })
        .collect();
    let mut started = Vec::new();
    for start in starts {
        started.push(start.await.unwrap_or(false));
    }
    let next = recalibration::next(&api.db, &api.device).await;
    let next = next.expect("a query").expect("a recalibration");
    (started, next.status)
}

/// The clients with keys of their own need no cloud
#[tokio::test]
async fn a_device_without_a_cloud_answers_no_cloud_and_keeps_no_events() {
    let no_cloud = |_: &_| {
        vec![
            ("CLOUD_URL", String::new()),
            ("CLOUD_PUBLIC_KEY_PATH", "no-such.pem".to_owned()),
        ]
    };
    let api = TestApi::with(0, no_cloud).await;
    let device = api.devices.default_device();
    let client = CloudClient::from_settings(device, private_key("private-runner-key.pem"));

    let asked = api.admin("GET", "/bookings/config").await;
    let health = api.anonymous("GET", "/health").await;
    let event = DeviceEvent::new(EventData::SwitchedOff(SwitchData { date: Utc::now() }));
    let told = send_event(&api.db, client.as_ref(), &event).await;

    assert_eq!(
        (asked.status, health.status),
        (401.try_into().unwrap(), 200.try_into().unwrap())
    );
    assert!(client.is_none());
    assert!(told.is_ok());
    let kept = api.db.fetch("SELECT id FROM cloud_event", &[]).await;
    assert!(kept.expect("a query").is_empty());
    assert!(api.cloud.sent_events().is_empty());
}
