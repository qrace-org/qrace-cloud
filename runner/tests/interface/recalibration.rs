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

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use qrace_runner::libs::config::device_parameters::DeviceCalibration;
use qrace_runner::services::recalibration;
use qrace_runner::services::recalibration::Recalibration;
use serde_json::{Value, json};

use crate::utils::runner::*;
use crate::utils::workers::*;

/// The full recalibration that is due first, if one is
async fn next(api: &TestApi) -> Option<Recalibration> {
    recalibration::next(&api.db, &api.device)
        .await
        .expect("a query")
}

/// Schedules the full recalibration, as an admin does
async fn init(api: &TestApi, query: &str) -> Response {
    api.admin("POST", &format!("/recalibration/init{query}"))
        .await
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
        .cloud("POST", "/recalibration/init", &cloud_user(&user))
        .await;
    let response = init(&api, "?interval=4").await;

    assert_eq!(refused.both(), (403, json!({"detail": "Forbidden"})));
    assert_eq!(response.both(), (200, json!({"status": "success"})));
    assert_eq!(next(&api).await.unwrap().interval, Some(4.0));
}

#[tokio::test]
async fn init_recalibration_without_interval() {
    let api = TestApi::start().await;
    let start_up = next(&api).await.unwrap();

    let response = init(&api, "").await;

    assert_eq!(response.both(), (200, json!({"status": "success"})));
    let next = next(&api).await.unwrap();
    assert_ne!(next.id, start_up.id);
    assert_eq!(next.interval, Some(10.0));
    assert!(next.due_at <= Utc::now());
}

#[tokio::test]
async fn init_recalibration_with_start_time() {
    let api = TestApi::start().await;
    let start = Utc::now() + TimeDelta::seconds(20);

    let response = init(&api, &format!("?start_timestamp={}", query_time(start))).await;

    assert_eq!(response.status, 200);
    let due = next(&api).await.unwrap().due_at;
    assert!((due - start).num_milliseconds().abs() < 1);
}

#[tokio::test]
async fn cancel_default_recalibration() {
    let api = TestApi::start().await;

    let response = api.admin("POST", "/recalibration/cancel").await;

    assert_eq!(response.both(), (200, json!({"status": "success"})));
    assert!(next(&api).await.is_none());
}

/// Whatever the server's own timezone
#[tokio::test]
async fn init_recalibration_reads_a_naive_start_time_as_utc() {
    let api = TestApi::start().await;
    let start = DateTime::from_timestamp(Utc::now().timestamp() + 3600, 0).unwrap();

    let naive = start.format("%Y-%m-%dT%H:%M:%S");
    init(&api, &format!("?start_timestamp={naive}")).await;

    assert_eq!(next(&api).await.unwrap().due_at, start);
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
    assert!(next(&api).await.is_some());
    let response = api.admin("POST", "/recalibration/cancel").await;

    assert_eq!(response.both(), (200, json!({"status": "success"})));
    assert!(next(&api).await.is_none());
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
        hooks.calibrator = Some(Arc::new(|_, _, _| Ok(Some(fake_calibration()))));
    });
    (api, worker)
}

/// The calibrations the cloud was sent after recalibrations
fn recalibrated(api: &TestApi) -> Vec<Value> {
    api.cloud
        .sent_events()
        .into_iter()
        .filter(|event| event["name"] == "recalibrated")
        .map(|event| event["data"].clone())
        .collect()
}

#[tokio::test]
async fn recalibration_sends_the_calibration_to_cloud() {
    let (api, mut worker) = recalibrating().await;
    let start_up = api.cloud.sent_events().len();
    worker.run_one().await;
    let sent = api.cloud.sent_events();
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
    let kept = executor.lock().unwrap().runner_config();
    let calibration: DeviceCalibration = serde_json::from_value(sent).unwrap();
    assert_eq!(
        kept.calibration_config,
        Some(calibration.to_calibration_config().unwrap())
    );
}

#[tokio::test]
async fn failed_recalibration_schedules_the_next() {
    let (api, mut worker) = recalibrating().await;
    worker.hook(|hooks| hooks.calibrator = Some(Arc::new(|_, _, _| Err(unexpected()))));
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
        hooks.calibrator = Some(Arc::new(|_, _, _| {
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
        worker.hook(|hooks| hooks.calibrator = Some(Arc::new(|_, _, _| Ok(None))));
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
    let claimed = recalibration::claim_due(&api.db, &api.device, &uuid4(), Utc::now(), None, &[])
        .await
        .unwrap()
        .expect("one due");
    let started = claimed.id;
    let _restarted = TestWorker::start(&api).await;
    let rows = recalibrations(&api).await;
    let abandoned = rows.iter().find(|row| row.1 == started).unwrap();
    assert_eq!(abandoned.0, "failed");
    assert!(rows.iter().all(|row| row.0 != "started"));
    assert!(abandoned.2.contains("stopped"));
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_recalibration_while_one_runs() {
    let (api, mut worker) = recalibrating().await;
    let db = api.db.clone();
    let device = api.device.clone();
    let runtime = tokio::runtime::Handle::current();
    worker.hook(|hooks| {
        hooks.calibrator = Some(Arc::new(move |_, _, _| {
            runtime
                .block_on(recalibration::stop(&db, &device))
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

#[tokio::test]
async fn none_starts_in_a_booking_for_calibration_or_if_it_may_last_until_one() {
    let api = TestApi::with(0, |_| {
        vec![("IS_CLOUD_CALIBRATION_ALLOWED", "true".to_owned())]
    })
    .await;
    let mut worker = TestWorker::start(&api).await;
    worker.hook(|hooks| hooks.calibrator = Some(Arc::new(|_, _, _| Ok(None))));
    assert_eq!(init(&api, "").await.status, 200);
    worker.run_one().await;
    // the run took ten minutes
    let sql = "UPDATE recalibration SET started_at = $1 WHERE status = 'finished'";
    let started_at = Utc::now() - TimeDelta::minutes(10);
    api.db.execute(sql, &[started_at.into()]).await.unwrap();
    let user = api.new_user().await;
    api.book_approved(&user, &["calibration"], 900.0, 600.0)
        .await;

    let mut started = Vec::new();
    // while there is time for it, while there is too little, in the booking and after it
    for passed in [0, 400, 600, 600] {
        assert_eq!(init(&api, "").await.status, 200);
        worker.pass(passed).await;
        worker.run().await;
        let rows = recalibrations(&api).await;
        started.push(rows.iter().filter(|row| row.0 == "finished").count());
        api.db.execute(sql, &[started_at.into()]).await.unwrap();
    }

    assert_eq!(started, [2, 2, 2, 3]);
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
