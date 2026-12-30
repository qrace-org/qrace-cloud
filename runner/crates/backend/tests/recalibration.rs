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

//! The recalibration routes, but for what needs a worker to recalibrate

mod common;
mod workers;

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use common::*;
use qrace_backend_config::device_parameters::DeviceCalibration;
use serde_json::{Value, json};
use workers::*;

/// What an admin is told of the full recalibration
async fn info(api: &TestApi) -> Value {
    let response = api.admin("GET", "/recalibration/info").await;
    assert_eq!(response.status, 200);
    response.json()
}

/// Schedules the full recalibration, as an admin does
async fn init(api: &TestApi, query: &str) -> Response {
    api.admin("POST", &format!("/recalibration/init{query}"))
        .await
}

/// When the next recalibration is due
fn due_at(info: &Value) -> DateTime<Utc> {
    let text = info["next_job_enqueued_at"].as_str().expect("a time");
    text.parse().expect("a time")
}

/// The time as a query writes it
fn query_time(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%dT%H:%M:%S%.6fZ").to_string()
}

/// The worker's part of the test is phase 4's
#[tokio::test]
async fn init_recalibration_with_interval() {
    let api = TestApi::start().await;
    let user = api.new_user().await;

    let refused = api
        .mss("POST", "/recalibration/init", &mss_user(&user))
        .await;
    let response = init(&api, "?interval=4").await;

    assert_eq!(refused.both(), (403, json!({"detail": "Forbidden"})));
    assert_eq!(response.both(), (200, json!({"status": "success"})));
    assert_eq!(info(&api).await["interval"], 4.0);
}

#[tokio::test]
async fn init_recalibration_without_interval() {
    let api = TestApi::start().await;
    let start_up = info(&api).await["next_job_id"].clone();

    let response = init(&api, "").await;

    assert_eq!(response.both(), (200, json!({"status": "success"})));
    let info = info(&api).await;
    assert_ne!(info["next_job_id"], start_up);
    assert_eq!(info["interval"], 10.0);
    assert!(due_at(&info) <= Utc::now());
}

#[tokio::test]
async fn init_recalibration_with_start_time() {
    let api = TestApi::start().await;
    let start = Utc::now() + TimeDelta::seconds(20);

    let response = init(&api, &format!("?start_timestamp={}", query_time(start))).await;

    assert_eq!(response.status, 200);
    let due = due_at(&info(&api).await);
    assert!((due - start).num_milliseconds().abs() < 1);
}

#[tokio::test]
async fn get_recalibration_info() {
    let api = TestApi::start().await;
    let initial = info(&api).await;
    let start = Utc::now() + TimeDelta::seconds(20);

    init(
        &api,
        &format!("?interval=4&start_timestamp={}", query_time(start)),
    )
    .await;
    let scheduled = info(&api).await;

    for (info, interval) in [(&initial, 10.0), (&scheduled, 4.0)] {
        let expected = json!({
            "current_job_id": null, "current_job_status": null,
            "current_job_started_at": null, "previous_job_id": null,
            "previous_job_status": null, "previous_job_started_at": null,
            "previous_job_ended_at": null, "previous_job_error": null,
            "next_job_id": info["next_job_id"], "next_job_status": "scheduled",
            "next_job_enqueued_at": info["next_job_enqueued_at"], "interval": interval
        });
        assert_eq!(info, &expected);
    }
    assert_ne!(initial["next_job_id"], scheduled["next_job_id"]);
}

#[tokio::test]
async fn cancel_default_recalibration() {
    let api = TestApi::start().await;

    let response = api.admin("POST", "/recalibration/cancel").await;

    assert_eq!(response.both(), (200, json!({"status": "success"})));
    assert_eq!(info(&api).await["next_job_id"], Value::Null);
}

/// Whatever the server's own timezone
#[tokio::test]
async fn init_recalibration_reads_a_naive_start_time_as_utc() {
    let api = TestApi::start().await;
    let start = DateTime::from_timestamp(Utc::now().timestamp() + 3600, 0).unwrap();

    let naive = start.format("%Y-%m-%dT%H:%M:%S");
    init(&api, &format!("?start_timestamp={naive}")).await;

    assert_eq!(due_at(&info(&api).await), start);
}

#[tokio::test]
async fn cancel_restarted_recalibration() {
    let api = TestApi::start().await;
    api.admin("POST", "/recalibration/cancel").await;
    let start = Utc::now() + TimeDelta::seconds(20);

    init(
        &api,
        &format!("?interval=4&start_timestamp={}", query_time(start)),
    )
    .await;
    assert_eq!(info(&api).await["next_job_status"], "scheduled");
    let response = api.admin("POST", "/recalibration/cancel").await;

    assert_eq!(response.both(), (200, json!({"status": "success"})));
    assert_eq!(info(&api).await["next_job_id"], Value::Null);
}

/// An API of a device that recalibrates as it starts, with a worker whose calibrator is
/// the fake
async fn recalibrating() -> (TestApi, TestWorker) {
    let api = TestApi::with(0, |_| {
        vec![("SHOULD_RECALIBRATE_AT_START", "true".to_owned())]
    })
    .await;
    let worker = TestWorker::start(&api).await;
    worker.hook(|hooks| {
        hooks.calibrator = Some(Arc::new(|_, _| Ok(Some(fake_calibration()))));
    });
    (api, worker)
}

/// The calibrations MSS was sent after recalibrations
fn recalibrated(api: &TestApi) -> Vec<Value> {
    api.mss
        .sent_events()
        .into_iter()
        .filter(|event| event["name"] == "recalibrated")
        .map(|event| event["data"].clone())
        .collect()
}

#[tokio::test]
async fn recalibration_sends_the_calibration_to_mss() {
    let (api, mut worker) = recalibrating().await;
    let start_up = api.mss.sent_events().len();
    worker.run_one().await;
    let sent = api.mss.sent_events();
    let [event] = &sent[start_up..] else {
        panic!("one event: {:?}", &sent[start_up..]);
    };
    assert_eq!(event["name"], "recalibrated");
    assert!(!event["data"]["qubits"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn recalibration_reaches_what_the_device_runs_and_serves() {
    let (api, mut worker) = recalibrating().await;
    let user = api.new_user().await;
    let before = api.get("/dynamic-properties", &user).await.json();
    worker.run_one().await;
    let sent = recalibrated(&api).pop().unwrap();
    let after = api.get("/dynamic-properties", &user).await.json();
    assert_ne!(before, sent);
    assert_eq!(after, sent);
    let executor = worker.device().executor.unwrap();
    let kept = executor.lock().unwrap().backend_config();
    let calibration: DeviceCalibration = serde_json::from_value(sent).unwrap();
    assert_eq!(
        kept.calibration_config,
        Some(calibration.to_calibration_config().unwrap())
    );
}

#[tokio::test]
async fn failed_recalibration_schedules_the_next() {
    let (api, mut worker) = recalibrating().await;
    worker.hook(|hooks| hooks.calibrator = Some(Arc::new(|_, _| Err(unexpected()))));
    worker.run_one().await;
    let [failed, upcoming] = &recalibrations(&api).await[..] else {
        panic!("two recalibrations");
    };
    assert_eq!(failed.0, "failed");
    assert!(failed.2.contains("lost"), "{}", failed.2);
    assert_eq!(upcoming.0, "scheduled");
}

#[tokio::test]
async fn a_recalibration_that_swallows_errors_still_stops_at_its_time_limit() {
    let (api, mut worker) = recalibrating().await;
    worker.set(|settings| settings.max_recalibration_queue_time = 1);
    worker.hook(|hooks| {
        hooks.calibrator = Some(Arc::new(|_, _| {
            // nothing ends the thread it is on
            std::thread::sleep(std::time::Duration::from_secs(8));
            Ok(None)
        }));
    });
    let started = std::time::Instant::now();
    let outcome = worker
        .scheduler
        .run(&mut worker.dispatcher, true, Some(1))
        .await
        .unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(7));
    assert!(outcome.is_stuck);
    let failed = &recalibrations(&api).await[0];
    assert_eq!(failed.0, "failed");
    assert!(
        failed.2.contains("took longer than 1 seconds"),
        "{}",
        failed.2
    );
}

#[tokio::test]
async fn ended_recalibrations_expire_after_their_ttl_but_the_last() {
    for (ttl, kept) in [(3600.0, vec![0, 1, 2]), (0.001, vec![1, 2])] {
        let api = TestApi::start().await;
        let mut worker = TestWorker::start(&api).await;
        worker.hook(|hooks| hooks.calibrator = Some(Arc::new(|_, _| Ok(None))));
        for _ in 0..2 {
            assert_eq!(init(&api, "").await.status, 200);
            worker.run_one().await;
        }
        let all = recalibrations(&api).await;
        worker.set(|settings| settings.recalibrations_ttl = ttl);
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        worker.run().await;
        let statuses: Vec<_> = all.iter().map(|row| row.0.as_str()).collect();
        assert_eq!(statuses, ["finished", "finished", "scheduled"]);
        let left: Vec<_> = recalibrations(&api)
            .await
            .into_iter()
            .map(|row| row.1)
            .collect();
        let expected: Vec<_> = kept.iter().map(|index| all[*index].1.clone()).collect();
        assert_eq!(left, expected, "ttl {ttl}");
    }
}

#[tokio::test]
async fn recalibration_left_started_by_a_dead_worker_fails_as_a_new_one_starts() {
    let (api, _worker) = recalibrating().await;
    let claimed =
        qrace_backend_recalibration::claim_due(&api.db, &api.device, &uuid4(), Utc::now(), &[])
            .await
            .unwrap()
            .expect("one due");
    let started = claimed.id;
    let _restarted = TestWorker::start(&api).await;
    let shown = info(&api).await;
    let rows = recalibrations(&api).await;
    let abandoned = rows.iter().find(|row| row.1 == started).unwrap();
    assert_eq!(abandoned.0, "failed");
    assert!(abandoned.2.contains("stopped"));
    assert_eq!(shown["current_job_id"], Value::Null);
    assert_eq!(shown["previous_job_id"], started.as_str());
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_recalibration_while_one_runs() {
    let (api, mut worker) = recalibrating().await;
    let db = api.db.clone();
    let device = api.device.clone();
    let runtime = tokio::runtime::Handle::current();
    worker.hook(|hooks| {
        hooks.calibrator = Some(Arc::new(move |_, _| {
            runtime
                .block_on(qrace_backend_recalibration::stop(&db, &device))
                .expect("a cancellation");
            Ok(None)
        }));
    });
    worker.run_one().await;
    let statuses: Vec<_> = recalibrations(&api)
        .await
        .into_iter()
        .map(|row| row.0)
        .collect();
    assert_eq!(statuses, ["finished"]);
}

/// The status, ID and error of each recalibration, the earliest first
async fn recalibrations(api: &TestApi) -> Vec<(String, String, String)> {
    let file = api.folder.path().join("booking.db");
    let pool = sqlx::SqlitePool::connect(&format!("sqlite://{}", file.display()))
        .await
        .expect("a database");
    let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT status, id, error FROM recalibration \
         ORDER BY started_at IS NULL, started_at",
    )
    .fetch_all(&pool)
    .await
    .expect("a query");
    pool.close().await;
    rows.into_iter()
        .map(|(status, id, error)| (status, id, error.unwrap_or_default()))
        .collect()
}
