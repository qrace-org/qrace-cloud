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

//! What every route does with MSS's signed headers, request ids, errors and an offline
//! device; `test_errors_map_to_their_status_codes` is in src/http.rs

mod common;

use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use common::*;
use qrace_backend::http::Api;
use serde_json::json;

/// Whether the text is a UUID of version 4
fn is_uuid4(text: &str) -> bool {
    uuid::Uuid::try_parse(text).is_ok_and(|id| id.get_version_num() == 4)
}

#[tokio::test]
async fn root() {
    for device in 0..DEVICES.len() {
        let api = TestApi::of(device).await;

        let response = api.get("/", "").await;

        let expected = json!({"message": "Welcome to the qrace backend"});
        assert_eq!(response.both(), (200, expected));
    }
}

/// For qrace-backend start and load balancers, which have no MSS signature
#[tokio::test]
async fn health_answers_without_mss_headers() {
    let api = TestApi::start().await;

    let response = api.anonymous("GET", "/health").await;

    assert_eq!(response.both(), (200, json!({"status": "ok"})));
}

#[tokio::test]
async fn root_invalid_headers() {
    let api = TestApi::start().await;
    let valid = mss_user("").headers("GET", "/");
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
        without("x-mss-user-id"),
        without("x-mss-request-id"),
        without("x-mss-timestamp"),
        without("x-mss-signature"),
        replaced("x-mss-signature", "bm90IGEgc2lnbmF0dXJl"),
        replaced("x-mss-user-id", "someone-else"),
    ];

    for headers in cases {
        let response = api.send("GET", "/", &headers, "").await;

        let expected = json!({"detail": "user not authenticated"});
        assert_eq!(response.both(), (401, expected), "{headers:?}");
    }
}

/// So that no one between MSS and the backend can turn on admin or move the headers
#[tokio::test]
async fn mss_signature_covers_is_admin_method_and_path() {
    let api = TestApi::start().await;
    for signed in [
        "-{nonce}-{timestamp}",
        "|{nonce}|{timestamp}|True|GET|/me",
        "|{nonce}|{timestamp}|True|POST|/users",
        "|{nonce}|{timestamp}||GET|/users",
    ] {
        let from = mss_admin();
        let message = signed
            .replace("{nonce}", &from.request_id)
            .replace("{timestamp}", &from.timestamp);
        let mut headers = from.headers("GET", "/users");
        headers.retain(|(name, _)| name != "x-mss-signature");
        headers.push(("x-mss-signature".to_owned(), Mss::sign(&message)));

        let response = api.send("GET", "/users", &headers, "").await;

        assert_eq!(response.status, 401, "{signed}");
    }
}

#[tokio::test]
async fn replayed_mss_headers_of_a_failed_request() {
    let api = TestApi::start().await;
    let from = mss_user(&uuid4());
    assert_eq!(api.mss("GET", "/me", &from).await.status, 404);

    let response = api.mss("GET", "/me", &from).await;

    let expected = json!({"detail": "user not authenticated"});
    assert_eq!(response.both(), (401, expected));
}

#[tokio::test]
async fn reused_mss_nonce_is_refused() {
    let api = TestApi::start().await;
    let from = mss_user("");
    api.mss("GET", "/", &from).await;

    assert_eq!(api.mss("GET", "/", &from).await.status, 401);
}

#[tokio::test]
async fn mss_timestamp_out_of_range_is_refused() {
    let api = TestApi::start().await;
    for seconds_from_now in [-NONCE_TTL - 10.0, 60.0] {
        let from = Mss {
            timestamp: (now_seconds() + seconds_from_now).to_string(),
            ..mss_user("")
        };

        assert_eq!(api.mss("GET", "/", &from).await.status, 401);
    }
}

#[tokio::test]
async fn offline_device_refuses_the_routes_that_change_or_list_its_work() {
    let api = TestApi::start().await;
    let id = uuid4();
    let refused = [
        ("DELETE", "/me".to_owned()),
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
        ("GET", "/".to_owned()),
        ("GET", "/me".to_owned()),
        ("POST", "/token".to_owned()),
        ("POST", "/users".to_owned()),
        ("GET", "/users".to_owned()),
        ("DELETE", format!("/users/{id}")),
        ("GET", "/bookings".to_owned()),
        ("GET", "/bookings/config".to_owned()),
        ("GET", "/static-properties".to_owned()),
        ("GET", "/dynamic-properties".to_owned()),
        ("GET", format!("/logfiles/{id}")),
        ("GET", "/recalibration/info".to_owned()),
        ("POST", "/switch/on".to_owned()),
        ("GET", "/switch/status".to_owned()),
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

/// X-Request-ID is MSS's x-mss-request-id, or a new one
#[tokio::test]
async fn every_response_carries_its_request_id() {
    let api = TestApi::start().await;
    let from = mss_user("");

    let answered = api.mss("GET", "/", &from).await;
    let refused = api.anonymous("GET", "/").await;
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
async fn start_a_device_thrice() -> (Vec<bool>, serde_json::Value) {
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
    let info = api.admin("GET", "/recalibration/info").await;
    (started, info.json()["next_job_status"].clone())
}
