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

//! The routes that switch a device off and on

use chrono::DateTime;
use serde_json::json;

use crate::utils::runner::*;

#[tokio::test]
async fn switch_tells_cloud_when() {
    let api = TestApi::start().await;

    api.admin("POST", "/switch/off").await;
    api.admin("POST", "/switch/on").await;

    let events = api.cloud.sent_events();
    let [.., off, on] = &events[..] else {
        panic!("{events:?}");
    };
    for (event, name) in [(off, "switched_off"), (on, "switched_on")] {
        assert_eq!(event["name"], name);
        let date = event["data"]["date"].as_str().unwrap();
        assert!(DateTime::parse_from_rfc3339(date).is_ok());
    }
}

/// A switched off device takes no job
#[tokio::test]
async fn switch_off() {
    let api = TestApi::start().await;
    api.publish().await;
    let user = api.new_user().await;
    let job_id = uuid4();
    let token = api.token(&user, &job_id).await;

    let response = api.admin("POST", "/switch/off").await;
    let is_off = api.is_off().await;
    let upload = api.upload(&token, &job_file(&job_id), "").await;

    assert_eq!(response.both(), (200, json!({"status": "success"})));
    assert!(is_off);
    let detail = json!({"detail": "system_test is offline"});
    assert_eq!(upload.both(), (503, detail));
    assert!(
        api.jobs()
            .find(None, None, 0, None)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn switch_on() {
    let api = TestApi::start().await;
    api.publish().await;
    let user = api.new_user().await;
    api.switch_off().await;

    let response = api.admin("POST", "/switch/on").await;
    let is_off = api.is_off().await;
    let (_, upload) = api.submit(&user).await;

    assert_eq!(response.both(), (200, json!({"status": "success"})));
    assert!(!is_off);
    assert_eq!(upload.status, 200);
}

#[tokio::test]
async fn switch_answers_502_when_cloud_refuses_the_event() {
    let api = TestApi::start().await;
    api.cloud.state.lock().unwrap().rejected_event_names = vec!["switched_off".to_owned()];

    assert_eq!(api.admin("POST", "/switch/off").await.status, 502);
}

#[tokio::test]
async fn switch_answers_504_when_cloud_does_not_answer() {
    let api = TestApi::start().await;
    api.cloud.state.lock().unwrap().is_silent = true;

    assert_eq!(api.admin("POST", "/switch/off").await.status, 504);
}

#[tokio::test]
async fn switch_answers_other_requests_while_it_tells_cloud() {
    let api = std::sync::Arc::new(TestApi::start().await);
    api.cloud.state.lock().unwrap().is_silent = true;

    let switching = tokio::spawn({
        let api = api.clone();
        async move { api.admin("POST", "/switch/off").await.status }
    });
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let response = api.get("/bookings/config", "").await;

    assert!(!switching.is_finished());
    assert_eq!(response.status, 200);
    assert_eq!(switching.await.unwrap(), 504);
}

#[tokio::test]
async fn a_cloud_does_not_administer_a_device_whose_laboratory_does() {
    let refusal = [("IS_CLOUD_ADMIN_ALLOWED", "false".to_owned())];
    let api = TestApi::with(0, |_| refusal.to_vec()).await;
    api.publish().await;

    for path in [
        "/switch/off",
        "/switch/on",
        "/recalibration/init",
        "/recalibration/cancel",
        "/recalibration/recipes/qubits/run",
        "/recalibration/runs/1/cancel",
    ] {
        let response = api.admin("POST", path).await;

        let message = "the laboratory of system_test administers it itself";
        assert_eq!(response.both(), (403, json!({"detail": message})), "{path}");
    }
    // it still sees how the device is calibrated, and forgets users
    let user = api.new_user().await;
    let runs = api.admin("GET", "/recalibration/runs").await;
    let forgotten = api.admin("DELETE", &format!("/users/{user}")).await;
    assert_eq!(runs.status, 200);
    assert_eq!(forgotten.status, 200);
}
