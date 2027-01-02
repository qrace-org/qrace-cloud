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

//! The job routes, but for what needs the workers to run the jobs

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeDelta, Utc};
use qrace_runner::libs::circuits;
use qrace_runner::libs::db;
use qrace_runner::libs::results;
use qrace_runner::libs::scheduler;
use qrace_runner::services::access;
use qrace_runner::services::devices;
use qrace_runner::services::jobs;
use qrace_runner::services::jobs::{Job, JobError, JobStatus, Stage, actions};
use serde_json::{Value, json};

use crate::utils::cloud;
use crate::utils::runner::*;
use crate::utils::workers::*;

/// The headers of a request that carries the job's token
fn bearer(token: &str) -> Vec<(String, String)> {
    vec![
        ("authorization".to_owned(), format!("Bearer {token}")),
        ("content-type".to_owned(), "application/json".to_owned()),
    ]
}

/// When the job is likely to start, as the API says
async fn read_start(api: &TestApi, job_id: &str, user_id: &str) -> Option<DateTime<Utc>> {
    let answer = api.get(&format!("/jobs/{job_id}/estimate"), user_id).await;
    assert_eq!(answer.status, 200);
    let starts_at = answer.json()["starts_at"].clone();
    serde_json::from_value(starts_at).expect("a time or null")
}

/// Cancels the job with its token
async fn cancel_with_token(api: &TestApi, job_id: &str, token: &str, body: Value) -> Response {
    let path = format!("/jobs/{job_id}/cancel");
    api.send("POST", &path, &bearer(token), body.to_string())
        .await
}

/// Cancels the job as the cloud's request, for the reason
async fn cancel_as(api: &TestApi, job_id: &str, from: &Cloud, reason: &str) -> Response {
    let body = json!({"reason": reason});
    api.json(&format!("/jobs/{job_id}/cancel"), from, &body)
        .await
}

/// A request of the cloud's, signed for the user as an admin
fn admin_of(user_id: &str) -> Cloud {
    Cloud {
        is_admin: Some("True".to_owned()),
        ..cloud_user(user_id)
    }
}

/// An API whose device has published its calibration, as a job's upload needs, and a user
/// of it
async fn ready() -> (TestApi, String) {
    let api = TestApi::start().await;
    api.publish().await;
    let user = api.new_user().await;
    (api, user)
}

/// Submits a job of the user's, and gets its id
async fn submit(api: &TestApi, user: &str) -> String {
    let (job_id, response) = api.submit(user).await;
    assert_eq!(response.status, 200, "{}", response.json());
    job_id
}

/// A job of the user uploaded with its token, which is given too
async fn submit_with_token(api: &TestApi, user: &str) -> (String, String) {
    let job_id = uuid4();
    let token = api.token(user, &job_id).await;
    let response = api.upload(&token, &job_file(&job_id), "").await;
    assert_eq!(response.status, 200, "{}", response.json());
    (job_id, token)
}

#[tokio::test]
async fn job_token_expires_after_jwt_ttl() {
    let api = TestApi::start().await;
    let job_id = uuid4();
    let claims = access::tokens::Claims {
        job_id: job_id.clone(),
        user_id: uuid4(),
        is_pulse_allowed: false,
        project_id: None,
    };
    let token = access::tokens::encode(&claims, JWT_SECRET, -1.0);

    let response = cancel_with_token(&api, &job_id, &token, json!({})).await;

    assert_eq!(response.status, 401);
}

#[tokio::test]
async fn job_token_is_valid_on_a_device_whose_current_date_is_past() {
    let folder = tempfile::tempdir().unwrap();
    let mock = cloud::MockCloud::start().await;
    let current = [("CURRENT_DATE", "2025-10-01T00:00:00Z")];
    let devices = settings(folder.path(), DEVICES[0], &mock.url, &current);
    let mut api = TestApi::start().await;
    api.router = qrace_runner::http::Api::start(&devices)
        .await
        .unwrap()
        .router();
    api.db = db::Db::connect(&devices.default_device().booking_db_url)
        .await
        .unwrap();
    let job_id = uuid4();
    let token = api.token(&uuid4(), &job_id).await;

    let response = cancel_with_token(&api, &job_id, &token, json!({})).await;

    assert_eq!(response.status, 404);
}

#[tokio::test]
async fn job_token_for_another_job_is_refused() {
    let api = TestApi::start().await;
    let token = api.token(&uuid4(), &uuid4()).await;

    let response = cancel_with_token(&api, &uuid4(), &token, json!({})).await;

    assert_eq!(response.status, 403);
}

#[tokio::test]
async fn submit_jobs_invalid_token() {
    let api = TestApi::start().await;

    let response = api.upload("token", &job_file(&uuid4()), "").await;

    assert_eq!(
        response.both(),
        (401, json!({"detail": "not authenticated"}))
    );
}

#[tokio::test]
async fn submit_jobs_without_token() {
    let api = TestApi::start().await;
    let headers = [(
        "content-type".to_owned(),
        "multipart/form-data; boundary=b".to_owned(),
    )];
    let body = format!(
        "--b\r\ncontent-disposition: form-data; name=\"upload_file\"; \
         filename=\"job.json\"\r\n\r\n{}\r\n--b--\r\n",
        job_file(&uuid4())
    );

    let response = api.send("POST", "/jobs", &headers, body).await;

    let expected = json!({"detail": "user not authenticated"});
    assert_eq!(response.both(), (401, expected));
}

#[tokio::test]
async fn upload_invalid_job() {
    let (api, user) = ready().await;
    let path = cloud::fixture("invalid_jobs_to_upload.json");
    let jobs: Vec<Value> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();

    for job in jobs {
        let token = api.token(&user, &uuid4()).await;

        let response = api.upload(&token, &job.to_string(), "").await;

        assert_eq!(response.status, 400, "{job}");
        let detail = response.detail();
        assert!(
            detail.as_str().unwrap().starts_with("Invalid file: "),
            "{detail}"
        );
    }
    assert!(
        api.jobs()
            .find(None, None, 0, None)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn duplicate_job_upload() {
    let (api, user) = ready().await;
    let job_id = uuid4();
    let token = api.token(&user, &job_id).await;
    let content = job_file(&job_id);

    let first = api.upload(&token, &content, "").await;
    let second = api.upload(&token, &content, "").await;
    let fresh = api.token(&user, &job_id).await;
    let third = api.upload(&fresh, &content, "").await;

    let expected = json!({"detail": format!("job {job_id} already exists")});
    assert_eq!(first.status, 200, "{}", first.json());
    assert_eq!(second.both(), (409, expected.clone()));
    assert_eq!(third.both(), (409, expected));
}

#[tokio::test]
async fn remove_job() {
    let (api, user) = ready().await;
    let (first, second) = (submit(&api, &user).await, submit(&api, &user).await);

    let response = api
        .cloud("DELETE", &format!("/jobs/{first}"), &cloud_user(&user))
        .await;

    assert_eq!(response.status, 200);
    let stored = api.jobs().find(None, None, 0, None).await.unwrap();
    let ids: Vec<_> = stored.into_iter().map(|job| job.job_id).collect();
    assert_eq!(ids, [second]);
}

#[tokio::test]
async fn remove_another_users_job() {
    let (api, user) = ready().await;
    let other = api.new_user().await;
    let job_id = submit(&api, &user).await;

    let response = api
        .cloud("DELETE", &format!("/jobs/{job_id}"), &cloud_user(&other))
        .await;

    let expected = json!({"detail": format!("Job {job_id} not found")});
    assert_eq!(response.both(), (404, expected));
    assert!(api.jobs().get_one(&job_id).await.is_ok());
}

#[tokio::test]
async fn admin_remove_job() {
    let (api, user) = ready().await;
    let admin = api.new_user().await;
    let job_id = submit(&api, &user).await;

    let response = api
        .cloud("DELETE", &format!("/jobs/{job_id}"), &admin_of(&admin))
        .await;

    assert_eq!(response.status, 200);
    assert!(api.jobs().get_one(&job_id).await.is_err());
}

#[tokio::test]
async fn unauthenticated_remove_job() {
    let (api, user) = ready().await;
    let (job_id, token) = submit_with_token(&api, &user).await;
    let path = format!("/jobs/{job_id}");
    let expected = json!({"detail": "user not authenticated"});

    let deleted = api.anonymous("DELETE", &path).await;
    let viewed = api.send("GET", &path, &bearer(&token), "").await;

    assert_eq!(deleted.both(), (401, expected.clone()));
    assert_eq!(viewed.both(), (401, expected));
    assert!(api.jobs().get_one(&job_id).await.is_ok());
}

#[tokio::test]
async fn view_job() {
    let (api, user) = ready().await;
    let (job_id, uploaded) = api.submit(&user).await;

    let response = api.get(&format!("/jobs/{job_id}"), &user).await;
    let missing = api.get(&format!("/jobs/{}", uuid4()), &user).await;

    assert_eq!(response.both(), (200, uploaded.json()));
    assert_eq!(response.json()["status"], "pending");
    assert_eq!(missing.status, 404);
}

#[tokio::test]
async fn unauthenticated_view_job() {
    let (api, user) = ready().await;
    let (job_id, token) = submit_with_token(&api, &user).await;
    let path = format!("/jobs/{job_id}");
    let expected = json!({"detail": "user not authenticated"});

    let anonymous = api.anonymous("GET", &path).await;
    let with_token = api.send("GET", &path, &bearer(&token), "").await;

    assert_eq!(anonymous.both(), (401, expected.clone()));
    assert_eq!(with_token.both(), (401, expected));
}

#[tokio::test]
async fn unauthorized_view_job() {
    let (api, user) = ready().await;
    let other = api.new_user().await;
    let job_id = submit(&api, &user).await;

    let response = api.get(&format!("/jobs/{job_id}"), &other).await;

    let expected = json!({"detail": format!("Job {job_id} not found")});
    assert_eq!(response.both(), (404, expected));
}

#[tokio::test]
async fn admin_view_job() {
    let (api, user) = ready().await;
    let admin = api.new_user().await;
    let job_id = submit(&api, &user).await;

    let response = api
        .cloud("GET", &format!("/jobs/{job_id}"), &admin_of(&admin))
        .await;

    assert_eq!(response.status, 200);
    assert_eq!(response.json()["user_id"], user);
}

#[tokio::test]
async fn a_waiting_job_says_when_it_is_likely_to_start() {
    let (api, mut worker, users) = with_worker(2).await;
    let first = submit_timed(&api, &users[0], 100.0).await;
    let second = submit_timed(&api, &users[1], 1.0).await;
    // compiles the first, which says how long it takes
    worker.run_one().await;

    let now = Utc::now();
    let starts = [
        read_start(&api, &first, &users[0]).await.unwrap(),
        read_start(&api, &second, &users[1]).await.unwrap(),
    ];

    assert!(starts[0] - now < TimeDelta::seconds(10), "{starts:?}");
    let wait = (starts[1] - starts[0]).as_seconds_f64();
    assert!((100.0..110.0).contains(&wait), "{starts:?}");

    worker.run().await;
    assert_eq!(read_start(&api, &first, &users[0]).await, None);
}

#[tokio::test]
async fn a_booking_that_nobody_approved_by_its_start_delays_no_job() {
    let (api, user) = ready().await;
    let now = Utc::now();
    let (start, end) = (now - TimeDelta::seconds(1), now + TimeDelta::hours(1));
    api.insert_pending("another", start, end).await;
    let job_id = submit(&api, &user).await;

    let starts_at = read_start(&api, &job_id, &user).await.unwrap();

    assert!(starts_at - now < TimeDelta::seconds(10), "{starts_at}");
}

#[tokio::test]
async fn only_who_sees_a_job_learns_when_it_starts() {
    let (api, user) = ready().await;
    let other = api.new_user().await;
    let path = format!("/jobs/{}/estimate", submit(&api, &user).await);

    assert_eq!(api.get(&path, &other).await.status, 404);
    assert_eq!(api.anonymous("GET", &path).await.status, 401);
}

#[tokio::test]
async fn jobs_are_listed_only_in_pages_of_at_most_a_thousand() {
    let api = TestApi::start().await;
    for query in ["?limit=0", "?limit=1001", "?skip=-1"] {
        let response = api.get(&format!("/jobs{query}"), "").await;

        assert_eq!(response.status, 422, "{query}");
    }
}

#[tokio::test]
async fn jobs_are_listed_a_hundred_at_a_time_unless_asked() {
    let api = TestApi::start().await;

    let response = api.get("/jobs", "").await;

    // the empty user has no profile, but lists its jobs
    assert_eq!(response.status, 200);
    assert_eq!(response.json()["limit"], 100);
}

/// The ids of the jobs of a page
fn ids(response: &Response) -> Vec<String> {
    response.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|job| job["job_id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn view_jobs() {
    let (api, user) = ready().await;
    let other = api.new_user().await;
    let mut own = Vec::new();
    for _ in 0..3 {
        own.push(submit(&api, &user).await);
        submit(&api, &other).await;
    }
    let mut all = ids(&api.get("/jobs", &user).await);
    all.sort();
    own.sort();
    assert_eq!(all, own);
    let ordered = ids(&api.get("/jobs", &user).await);

    for (skip, limit) in [(0, 100), (0, 1), (1, 2), (5, 2)] {
        let response = api
            .get(&format!("/jobs?skip={skip}&limit={limit}"), &user)
            .await;

        let expected: Vec<_> = ordered.iter().skip(skip).take(limit).cloned().collect();
        assert_eq!(response.status, 200);
        assert_eq!(ids(&response), expected);
        // without the fields that are null
        assert!(!response.body.windows(4).any(|bytes| bytes == b"null"));
    }
}

#[tokio::test]
async fn view_jobs_by_status() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let statuses = [
        JobStatus::Pending,
        JobStatus::Executing,
        JobStatus::Failed,
        JobStatus::Successful,
        JobStatus::Cancelled,
    ];
    let mut jobs = Vec::new();
    for status in statuses {
        jobs.push(api.insert_job(&user, status).await);
    }

    for job in jobs {
        let status = job.status.as_str();
        let response = api.get(&format!("/jobs?status={status}"), &user).await;

        assert_eq!(ids(&response), [job.job_id]);
    }
}

#[tokio::test]
async fn unauthenticated_view_jobs() {
    let api = TestApi::start().await;
    let token = api.token(&uuid4(), &uuid4()).await;
    let expected = json!({"detail": "user not authenticated"});

    let anonymous = api.anonymous("GET", "/jobs").await;
    let with_token = api.send("GET", "/jobs", &bearer(&token), "").await;

    assert_eq!(anonymous.both(), (401, expected.clone()));
    assert_eq!(with_token.both(), (401, expected));
}

/// The job is stored as cancelled, for the reason
async fn assert_cancelled(api: &TestApi, job_id: &str, reason: &str) {
    let job = api.jobs().get_one(job_id).await.unwrap();
    assert_eq!(job.status, JobStatus::Cancelled);
    assert_eq!(job.cancellation_reason.as_deref(), Some(reason));
}

#[tokio::test]
async fn cancel_job_via_cloud() {
    let (api, user) = ready().await;
    let job_id = submit(&api, &user).await;

    let response = cancel_as(&api, &job_id, &cloud_user(&user), "just testing").await;

    let detail = format!("Job of id {job_id} cancelled");
    let expected = json!({"status": "success", "detail": detail});
    assert_eq!(response.both(), (200, expected));
    assert_cancelled(&api, &job_id, "just testing").await;
}

#[tokio::test]
async fn cancel_job_directly() {
    let (api, user) = ready().await;
    let (job_id, token) = submit_with_token(&api, &user).await;

    let body = json!({"reason": "just testing"});
    let response = cancel_with_token(&api, &job_id, &token, body).await;

    assert_eq!(response.status, 200);
    assert_cancelled(&api, &job_id, "just testing").await;
    let stored = api.jobs().get_one(&job_id).await.unwrap();
    assert_eq!(stored.stage, Stage::PreProcQ);
}

/// A job cancelled with its job token, not through the cloud, still reaches the cloud
#[tokio::test]
async fn job_cancelled_directly_is_sent_to_cloud() {
    let (api, user) = ready().await;
    let (job_id, token) = submit_with_token(&api, &user).await;

    let body = json!({"reason": "just testing"});
    cancel_with_token(&api, &job_id, &token, body).await;

    let events = api.cloud.sent_events();
    let update = events
        .iter()
        .rev()
        .find(|event| event["name"] == "job_updated")
        .expect("an update");
    assert_eq!(update["data"]["job_id"], job_id);
    assert_eq!(update["data"]["status"], "cancelled");
    assert_eq!(update["data"]["cancellation_reason"], "just testing");
}

#[tokio::test]
async fn api_answers_its_health_check_while_a_cancel_waits_on_cloud() {
    for is_delete in [false, true] {
        let (api, user) = ready().await;
        let job_id = submit(&api, &user).await;
        api.cloud.state.lock().unwrap().is_silent = true;
        let told_before = api.cloud.sent_events().len();
        let api = Arc::new(api);

        let waiting = tokio::spawn({
            let (api, user) = (api.clone(), user.clone());
            async move {
                if is_delete {
                    let path = format!("/jobs/{job_id}");
                    api.cloud("DELETE", &path, &cloud_user(&user)).await.status
                } else {
                    cancel_as(&api, &job_id, &cloud_user(&user), "no")
                        .await
                        .status
                }
            }
        });
        while api.cloud.sent_events().len() == told_before {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        let response = api.anonymous("GET", "/health").await;

        assert!(!waiting.is_finished());
        assert_eq!(response.status, 200);
        assert_eq!(waiting.await.unwrap(), 200);
    }
}

/// Whether the job was asked to wait for the time outside bookings
async fn is_booking_excluded(api: &TestApi, job_id: &str) -> bool {
    let db::Db::Sqlite(pool) = &api.db else {
        panic!("the tests run on SQLite");
    };
    let row: (bool,) = sqlx::query_as("SELECT is_booking_excluded FROM job WHERE job_id = $1")
        .bind(job_id)
        .fetch_one(pool)
        .await
        .unwrap();
    row.0
}

#[tokio::test]
async fn job_forced_to_the_normal_queue_waits_outside_bookings() {
    let (api, user) = ready().await;
    for (query, expected) in [("?force_normal_queue=true", true), ("", false)] {
        let job_id = uuid4();
        let token = api.token(&user, &job_id).await;

        let response = api.upload(&token, &job_file(&job_id), query).await;

        assert_eq!(response.status, 200);
        assert_eq!(is_booking_excluded(&api, &job_id).await, expected);
    }
}

#[tokio::test]
async fn an_upload_that_loses_a_job_id_to_another_leaves_its_file_alone() {
    let (api, user) = ready().await;
    let job_id = submit(&api, &user).await;
    let settings = api.devices.default_device();
    let pool = settings.job_upload_pool();
    let uploaded = std::fs::read(pool.join(&job_id)).unwrap();

    // as if both had been found to be new at the same time
    let late = actions::Upload {
        job_id: job_id.clone(),
        user_id: "another".to_owned(),
        content: b"another's circuits",
        key: None,
        estimated_duration: 1.0,
        project_id: None,
        is_booking_excluded: false,
    };
    let refused = actions::enqueue(&api.jobs(), &api.db, settings, &api.device, late).await;

    assert!(matches!(refused, Err(JobError::Exists(_))), "{refused:?}");
    assert_eq!(std::fs::read(pool.join(&job_id)).unwrap(), uploaded);
    assert_eq!(std::fs::read_dir(&pool).unwrap().count(), 1);
}

#[tokio::test]
async fn files_of_a_deleted_job_are_deleted() {
    let (api, user) = ready().await;
    let job_id = submit(&api, &user).await;
    let settings = api.devices.default_device();
    let files = [
        settings.job_upload_pool().join(&job_id),
        settings.log_file_pool().join(format!("{job_id}.npz")),
    ];
    std::fs::write(&files[1], "results").unwrap();
    assert!(files.iter().all(|file| file.exists()));

    api.cloud("DELETE", &format!("/jobs/{job_id}"), &cloud_user(&user))
        .await;

    assert!(files.iter().all(|file| !file.exists()));
}

#[tokio::test]
async fn experiment_folder_of_a_deleted_job_is_deleted() {
    let (api, user) = ready().await;
    let job_id = submit(&api, &user).await;
    let folder = api
        .devices
        .default_device()
        .executor_data_dir()
        .join(&job_id);
    std::fs::create_dir_all(&folder).unwrap();
    api.jobs()
        .set_experiment_folder(&job_id, folder.to_str().unwrap())
        .await
        .unwrap();

    api.cloud("DELETE", &format!("/jobs/{job_id}"), &cloud_user(&user))
        .await;

    assert!(!folder.exists());
}

#[tokio::test]
async fn cloud_admin_new_to_the_device_views_and_cancels_job() {
    let (api, user) = ready().await;
    let job_id = submit(&api, &user).await;
    let admin = uuid4();

    let viewed = api
        .cloud("GET", &format!("/jobs/{job_id}"), &admin_of(&admin))
        .await;
    let cancelled = cancel_as(&api, &job_id, &admin_of(&admin), "no").await;

    assert_eq!(viewed.status, 200);
    assert_eq!(cancelled.status, 200);
}

#[tokio::test]
async fn cancel_finished_job() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let job = api.insert_job(&user, JobStatus::Successful).await;

    let response = cancel_as(&api, &job.job_id, &cloud_user(&user), "no").await;

    assert_eq!(response.status, 406);
    let stored = api.jobs().get_one(&job.job_id).await.unwrap();
    assert_eq!(stored.status, JobStatus::Successful);
}

#[tokio::test]
async fn remove_cancelled_job() {
    let (api, user) = ready().await;
    let job_id = submit(&api, &user).await;
    cancel_as(&api, &job_id, &cloud_user(&user), "no").await;

    let response = api
        .cloud("DELETE", &format!("/jobs/{job_id}"), &cloud_user(&user))
        .await;

    assert_eq!(response.status, 200);
    assert!(api.jobs().get_one(&job_id).await.is_err());
}

#[tokio::test]
async fn cancel_another_users_job() {
    let (api, user) = ready().await;
    let other = api.new_user().await;
    let job_id = submit(&api, &user).await;

    let response = cancel_as(&api, &job_id, &cloud_user(&other), "just testing").await;

    let expected = json!({"detail": format!("Job {job_id} not found")});
    assert_eq!(response.both(), (404, expected));
    let stored = api.jobs().get_one(&job_id).await.unwrap();
    assert_eq!(stored.status, JobStatus::Pending);
}

#[tokio::test]
async fn admin_cancel_job() {
    let (api, user) = ready().await;
    let admin = api.new_user().await;
    let job_id = submit(&api, &user).await;

    let response = cancel_as(&api, &job_id, &admin_of(&admin), "just testing").await;

    assert_eq!(response.status, 200);
    assert_cancelled(&api, &job_id, "just testing").await;
}

#[tokio::test]
async fn unauthenticated_cancel_job() {
    let (api, user) = ready().await;
    let job_id = submit(&api, &user).await;
    let headers = [("content-type".to_owned(), "application/json".to_owned())];

    let path = format!("/jobs/{job_id}/cancel");
    let response = api.send("POST", &path, &headers, r#"{"reason":"x"}"#).await;

    let expected = json!({"detail": "user not authenticated"});
    assert_eq!(response.both(), (401, expected));
}

/// An API with a heavy and light worker of its device, and as many users
async fn with_worker(users: usize) -> (TestApi, TestWorker, Vec<String>) {
    with_users(TestApi::start().await, users).await
}

/// What [`with_worker`] makes, of a device that its laboratory lets users calibrate
async fn with_calibration_allowed(users: usize) -> (TestApi, TestWorker, Vec<String>) {
    let allowed = ("IS_CLOUD_CALIBRATION_ALLOWED", "true".to_owned());
    with_users(TestApi::with(0, |_| vec![allowed]).await, users).await
}

/// A worker of the API's device, and as many users
async fn with_users(api: TestApi, users: usize) -> (TestApi, TestWorker, Vec<String>) {
    let worker = TestWorker::start(&api).await;
    let mut made = Vec::new();
    for _ in 0..users {
        made.push(api.new_user().await);
    }
    (api, worker, made)
}

/// Uploads a job of each duration, the users taking turns
async fn submit_all(api: &TestApi, users: &[String], durations: &[f64]) -> Vec<String> {
    let mut jobs = Vec::new();
    for (index, duration) in durations.iter().enumerate() {
        jobs.push(submit_timed(api, &users[index % users.len()], *duration).await);
    }
    jobs
}

/// Every job of the device
async fn stored(api: &TestApi) -> Vec<Job> {
    stored_jobs(&api.jobs()).await
}

/// The job of the id
async fn job(api: &TestApi, job_id: &str) -> Job {
    api.jobs().get_one(job_id).await.expect("the job")
}

/// When the job's execution started
fn execution_start(job: &Job) -> chrono::DateTime<chrono::Utc> {
    let started = job
        .timestamps
        .as_ref()
        .and_then(|stamps| stamps.execution.as_ref())
        .and_then(|pair| pair.started.clone())
        .expect("an execution");
    chrono::DateTime::parse_from_rfc3339(&started)
        .expect("a time")
        .to_utc()
}

/// The jobs' IDs in the order their executions started
async fn execution_order(api: &TestApi) -> Vec<String> {
    let mut jobs: Vec<Job> = stored(api)
        .await
        .into_iter()
        .filter(|job| job.status == JobStatus::Successful)
        .collect();
    jobs.sort_by_key(execution_start);
    jobs.into_iter().map(|job| job.job_id).collect()
}

#[tokio::test]
async fn submit_jobs_no_booking() {
    let (api, mut worker, users) = with_worker(4).await;
    // the last the shortest, which a queue that ran the shortest first would run first
    let jobs = submit_all(&api, &users, &[0.4, 1.0, 0.1]).await;
    worker.run().await;
    assert_eq!(execution_order(&api).await, jobs);
    for (job_id, duration) in jobs.iter().zip([0.4, 1.0, 0.1]) {
        let job = job(&api, job_id).await;
        assert_eq!(job.status, JobStatus::Successful);
        assert_eq!(job.stage, Stage::FinalW);
        assert_eq!(job.estimated_duration, Some(duration));
        let url = format!("http://localhost:8010/logfiles/{job_id}");
        assert_eq!(job.download_url, Some(url));
        assert!(job.result.is_some());
    }
}

#[tokio::test]
async fn submit_jobs_in_active_booking() {
    let (api, mut worker, users) = with_worker(3).await;
    worker.start_booking(&api, &users[2], 180.0).await;
    let end = worker.bookings(&api).await[0].end_utc;
    let jobs = submit_all(&api, &users, &[14.0, 120.0, 126.0, 60.0]).await;
    worker.run_until_done().await;
    let booker = [&jobs[2]];
    for job_id in &jobs {
        let job = job(&api, job_id).await;
        assert_eq!(job.status, JobStatus::Successful);
        if booker.contains(&job_id) {
            assert!(worker.started_at(job_id) < end);
        } else {
            assert!(worker.started_at(job_id) >= end);
        }
    }
}

#[tokio::test]
async fn members_run_in_turn_in_the_booking_of_their_project_and_others_wait() {
    let (api, mut worker, users) = with_worker(3).await;
    worker
        .start_booking_for(&api, (&users[0], "p1"), 180.0)
        .await;
    let end = worker.bookings(&api).await[0].end_utc;
    let mut jobs = Vec::new();
    // a stranger, both members in turn, and the booker for another project and for none
    for (user, project) in [
        (2, json!("p2")),
        (1, json!("p1")),
        (0, json!("p1")),
        (1, json!("p1")),
        (0, json!("p2")),
        (0, Value::Null),
    ] {
        jobs.push(submit_timed_for(&api, &users[user], project, 20.0).await);
    }

    // longer than the members leave the chip idle
    worker.run_until_done().await;

    let order = execution_order(&api).await;
    let members = [&jobs[1], &jobs[2], &jobs[3]];
    assert_eq!(order[..3].iter().collect::<Vec<_>>(), members);
    for job_id in members {
        assert!(worker.started_at(job_id) < end);
    }
    let last_member = worker.started_at(&jobs[3]) + TimeDelta::seconds(20);
    for job_id in [&jobs[0], &jobs[4], &jobs[5]] {
        let waited = worker.started_at(job_id) - last_member;
        assert!(waited >= TimeDelta::seconds(MAX_IDLE), "{waited}");
    }
}

#[tokio::test]
async fn a_members_job_longer_than_what_is_left_of_the_projects_booking_fails() {
    let (api, mut worker, users) = with_worker(2).await;
    worker
        .start_booking_for(&api, (&users[0], "p1"), 180.0)
        .await;
    let of_project = submit_timed_for(&api, &users[1], json!("p1"), 60.0).await;
    let of_booker = submit_timed(&api, &users[0], 60.0).await;
    worker.pass(130).await;

    worker.run_one().await;
    worker.run_one().await;

    assert_eq!(job(&api, &of_project).await.status, JobStatus::Failed);
    assert_eq!(job(&api, &of_booker).await.status, JobStatus::Pending);
}

#[tokio::test]
async fn nothing_of_others_starts_in_a_booking_for_calibration() {
    for (task_types, is_own_run) in [
        (&["calibration"][..], false),
        (&["ordinary", "calibration"][..], true),
    ] {
        let (api, mut worker, users) = with_calibration_allowed(2).await;
        api.book_approved(&users[0], task_types, AHEAD as f64, 300.0)
            .await;
        worker.pass(AHEAD).await;
        let end = worker.bookings(&api).await[0].end_utc;
        let other = submit_timed(&api, &users[1], 10.0).await;
        let own = submit_timed(&api, &users[0], 20.0).await;

        // longer than others would wait in another booking
        worker.run_until_done().await;

        assert!(worker.started_at(&other) >= end);
        assert_eq!(worker.started_at(&own) < end, is_own_run, "{task_types:?}");
    }
}

#[tokio::test]
async fn a_booking_that_nobody_has_approved_keeps_no_job_once_it_starts() {
    let (api, mut worker, users) = with_calibration_allowed(2).await;
    let booked = api
        .book_to(&users[0], &["calibration"], AHEAD as f64, 300.0)
        .await;
    assert_eq!(booked.status, 200, "{}", booked.json());
    let job_id = submit_timed(&api, &users[1], 600.0).await;
    worker.run().await;
    // its time is kept until then
    assert_eq!(job(&api, &job_id).await.status, JobStatus::Pending);

    worker.pass(AHEAD).await;
    worker.run().await;

    assert_eq!(job(&api, &job_id).await.status, JobStatus::Successful);
    assert!(api.stored_bookings().await.is_empty());
}

#[tokio::test]
async fn submit_jobs_in_idle_booking() {
    let (api, mut worker, users) = with_worker(3).await;
    worker.start_booking(&api, &users[0], 300.0).await;
    let end = worker.bookings(&api).await[0].end_utc;
    let jobs = submit_all(&api, &users, &[14.0, 60.0, 66.0, 12.0]).await;
    worker.run_until_done().await;
    assert!(worker.started_at(&jobs[0]) < end);
    // the others' jobs run in the booking too, once the booker is idle
    assert!(worker.started_at(&jobs[1]) < end);
    for job_id in &jobs {
        assert_eq!(job(&api, job_id).await.status, JobStatus::Successful);
    }
}

#[tokio::test]
async fn submit_jobs_in_idle_booking_before_another() {
    let (api, mut worker, users) = with_worker(3).await;
    worker.start_booking(&api, &users[0], 120.0).await;
    // the others' 60 s and 18 s jobs start once the booker has been idle for MAX_IDLE, at
    // 81 s, and end at 159 s; the next booking leaves them the most of a minute more
    assert_eq!(api.book(&users[0], 216.0, 180.0).await.status, 200);
    let next_start = worker.bookings(&api).await[1].start_utc;
    // the booker's are the first, the fourth and the seventh
    let durations = [12.0, 180.0, 240.0, 174.0, 60.0, 18.0, 9.0];
    let jobs = submit_all(&api, &users, &durations).await;
    worker.run_until_done().await;

    assert_eq!(job(&api, &jobs[0]).await.status, JobStatus::Successful);
    let too_long = job(&api, &jobs[3]).await;
    assert_eq!(too_long.status, JobStatus::Failed);
    let reason = too_long.failure_reason.unwrap_or_default();
    assert!(reason.contains("job too long for the time left in the booking"));
    let sent = job_updates(&api);
    assert!(
        sent.iter()
            .any(|update| update["job_id"] == jobs[3].as_str() && update["status"] == "failed")
    );
    let order = execution_order(&api).await;
    let mut before = Vec::new();
    let mut after = Vec::new();
    // the seventh is the booker's too
    for job_id in order.iter().filter(|id| **id != jobs[0] && **id != jobs[6]) {
        if worker.started_at(job_id) < next_start {
            before.push(job_id.clone());
        } else {
            after.push(job_id.clone());
        }
    }
    assert_eq!(before, [jobs[4].clone(), jobs[5].clone()]);
    assert_eq!(after, [jobs[1].clone(), jobs[2].clone()]);
}

#[tokio::test]
async fn booker_job_longer_than_the_time_left_fails() {
    let (api, mut worker, users) = with_worker(1).await;
    worker.start_booking(&api, &users[0], 180.0).await;
    let job_id = submit_timed(&api, &users[0], 60.0).await;
    worker.pass(130).await;
    worker.run_one().await;
    let job = job(&api, &job_id).await;
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(
        job.failure_reason.as_deref(),
        Some("job too long for the time left in the booking")
    );
}

#[tokio::test]
async fn a_job_cancelled_while_it_runs_stays_until_it_tells_how_long_it_ran() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.5).await;
    worker.run_one().await;
    let (has_started, started) = tokio::sync::oneshot::channel();
    let (may_end, ending) = std::sync::mpsc::channel();
    let (has_started, ending) = (Mutex::new(Some(has_started)), Mutex::new(ending));
    worker.hook(|hooks| {
        hooks.after_run = Some(Arc::new(move |_| {
            let _ = has_started.lock().unwrap().take().map(|told| told.send(()));
            ending.lock().unwrap().recv().expect("a cancellation");
            std::thread::sleep(std::time::Duration::from_millis(500));
            Ok(())
        }));
    });
    let cancel = async {
        started.await.expect("an execution");
        cancel_as(&api, &job_id, &cloud_user(&users[0]), "enough").await
    };
    let path = format!("/jobs/{job_id}");
    let delete = async || {
        api.cloud("DELETE", &path, &cloud_user(&users[0]))
            .await
            .status
    };
    let cancel_and_delete = async {
        let both = (cancel.await, delete().await);
        may_end.send(()).expect("a running job");
        both
    };
    let ((), (response, deleted)) = tokio::join!(worker.run_one(), cancel_and_delete);
    assert_eq!(response.status, 200, "{}", response.json());
    assert_eq!(deleted, 409);

    // from the API as it was cancelled and from the worker once it had run, whichever arrives first
    let updates = job_updates(&api);
    let cancelled = updates
        .iter()
        .filter(|update| update["status"] == "cancelled");
    let durations: Vec<_> = cancelled
        .map(|update| update["actual_duration"].as_f64())
        .collect();
    assert_eq!(durations.len(), 2, "{updates:?}");
    assert!(durations.contains(&None), "{durations:?}");
    assert!(
        durations.iter().flatten().all(|seconds| *seconds >= 0.5),
        "{durations:?}"
    );
    worker.run().await;
    assert_eq!(job(&api, &job_id).await.status, JobStatus::Cancelled);
    assert_eq!(delete().await, 200);
}

#[tokio::test]
async fn others_jobs_run_once_a_booker_whose_execution_failed_is_idle() {
    let (api, mut worker, users) = with_worker(2).await;
    worker.start_booking(&api, &users[0], 600.0).await;
    let booker_job = submit_timed(&api, &users[0], 0.2).await;
    worker.hook(|hooks| hooks.before_run = Some(Arc::new(|_| Err(unexpected()))));
    worker.run().await;
    worker.hook(|hooks| hooks.before_run = None);
    let other_job = submit_timed(&api, &users[1], 0.2).await;
    worker.pass(MAX_IDLE).await;
    worker.run().await;
    assert_eq!(job(&api, &booker_job).await.status, JobStatus::Failed);
    assert_eq!(job(&api, &other_job).await.status, JobStatus::Successful);
}

#[tokio::test]
async fn job_whose_booking_ended_in_preprocessing_runs() {
    let (api, mut worker, users) = with_worker(2).await;
    worker.start_booking(&api, &users[0], 120.0).await;
    let job_id = submit_timed(&api, &users[1], 0.2).await;
    worker.pass(121).await;
    worker.run().await;
    assert_eq!(job(&api, &job_id).await.status, JobStatus::Successful);
}

#[tokio::test]
async fn submit_long_jobs_before_booking() {
    let (api, mut worker, users) = with_worker(3).await;
    assert_eq!(api.book(&users[0], 132.0, 204.0).await.status, 200);
    // the booker's are the first and the fourth; the fourth ends too late in the booking for
    // the others' to run in it
    let durations = [18.0, 180.0, 240.0, 150.0, 54.0, 12.0, 6.0];
    let users_of = [0, 1, 2, 0, 1, 2, 1];
    let mut jobs = Vec::new();
    for (duration, user) in durations.iter().zip(users_of) {
        jobs.push(submit_timed(&api, &users[user], *duration).await);
    }
    worker.run_until_done().await;
    // those short enough first, then the booker's long one in its booking, then the
    // others' long ones in their order
    let expected: Vec<String> = [0, 4, 5, 6, 3, 1, 2]
        .iter()
        .map(|index: &usize| jobs[*index].clone())
        .collect();
    assert_eq!(execution_order(&api).await, expected);
}

/// What makes one stage of a job fail
#[derive(Debug, Clone, Copy)]
enum Failure {
    Preprocessing,
    Execution,
    Postprocessing,
    PreprocessingTimeout,
    ExecutionTimeout,
    PostprocessingTimeout,
}

const FAILURES: [(Failure, &str); 6] = [
    (Failure::Preprocessing, "unexpected error during execution"),
    (Failure::Execution, "unexpected error during execution"),
    (Failure::Postprocessing, "error during post processing"),
    (Failure::PreprocessingTimeout, "timed out"),
    (Failure::ExecutionTimeout, "timed out"),
    (
        Failure::PostprocessingTimeout,
        "error during post processing",
    ),
];

/// Makes the worker fail the way given
fn set_failure(worker: &mut TestWorker, failure: Failure) {
    let fail: Hook = Arc::new(|_| Err(unexpected()));
    let dawdle: Hook = Arc::new(|_| {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        Ok(())
    });
    match failure {
        Failure::Preprocessing => worker.hook(|hooks| hooks.before_preprocess = Some(fail)),
        Failure::Execution => worker.hook(|hooks| hooks.before_run = Some(fail)),
        Failure::Postprocessing => {
            worker.dispatcher.devices[0].read_results =
                Arc::new(|_| Err(results::ResultsError::Invalid("unreadable".to_owned())));
        }
        Failure::PreprocessingTimeout => {
            worker.set(|settings| settings.max_preprocessing_time = 1);
            worker.hook(|hooks| hooks.before_preprocess = Some(dawdle));
        }
        Failure::ExecutionTimeout => {
            worker.set(|settings| settings.max_execution_time = 1);
            worker.hook(|hooks| hooks.before_run = Some(dawdle));
        }
        Failure::PostprocessingTimeout => {
            worker.set(|settings| settings.max_postprocessing_time = 1);
            worker.dispatcher.devices[0].read_results = Arc::new(|path| {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                results::read_job(path)
            });
        }
    }
}

#[tokio::test]
async fn failed_job_is_marked_failed_and_sent_to_cloud() {
    for (failure, reason) in FAILURES {
        let (api, mut worker, users) = with_worker(1).await;
        set_failure(&mut worker, failure);
        let job_id = submit_timed(&api, &users[0], 0.2).await;
        worker.run().await;
        let job = job(&api, &job_id).await;
        assert_eq!(job.status, JobStatus::Failed, "{failure:?}");
        assert_eq!(job.failure_reason.as_deref(), Some(reason), "{failure:?}");
        let sent = job_updates(&api);
        assert_eq!(sent.last().unwrap()["status"], "failed", "{failure:?}");
    }
}

#[tokio::test]
async fn finished_job_is_sent_to_cloud_with_its_results() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.run().await;
    let sent = job_updates(&api);
    assert!(
        sent.iter()
            .all(|update| update["job_id"] == job_id.as_str())
    );
    let last = sent.last().unwrap();
    assert_eq!(last["status"], "successful");
    assert!(!last["result"]["memory"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn worker_deadline_covers_the_whole_time_limit_of_its_stage() {
    let api = TestApi::start().await;
    let pool = circuits::CircuitPool::new(1).unwrap();
    let (device, hooks) = resources(&api, &pool).await;
    let limit = device.settings.max_execution_time;
    let deadline = scheduler::WorkerDeadline::new();
    let mut dispatcher = qrace_runner::cli::worker::Dispatcher::new(vec![device], true, true, pool);
    let mut scheduler = scheduler::Scheduler::new(Some(deadline.clone()));
    dispatcher.should_wait_while_offline = false;
    let left = Arc::new(Mutex::new(0.0));
    let seen = left.clone();
    hooks.lock().unwrap().before_run = Some(Arc::new(move |_| {
        *seen.lock().unwrap() = deadline.seconds_left();
        Ok(())
    }));
    let user = api.new_user().await;
    submit_timed(&api, &user, 0.2).await;
    scheduler.run(&mut dispatcher, true, None).await.unwrap();
    assert!(*left.lock().unwrap() > limit as f64);
}

#[tokio::test]
async fn job_finished_while_cloud_is_unreachable_reaches_it_once_back() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    api.cloud.set_unreachable(true).await;
    worker.run().await;
    assert_eq!(job(&api, &job_id).await.status, JobStatus::Successful);
    api.cloud.set_unreachable(false).await;
    worker.run().await;
    let last = job_updates(&api).pop().unwrap();
    assert_eq!(last["status"], "successful");
    assert!(!last["result"]["memory"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn job_failed_while_cloud_is_unreachable_reaches_it_once_back() {
    for (failure, _) in FAILURES {
        let (api, mut worker, users) = with_worker(1).await;
        set_failure(&mut worker, failure);
        let job_id = submit_timed(&api, &users[0], 0.2).await;
        api.cloud.set_unreachable(true).await;
        worker.run().await;
        assert_eq!(job(&api, &job_id).await.status, JobStatus::Failed);
        api.cloud.set_unreachable(false).await;
        worker.run().await;
        let last = job_updates(&api).pop().unwrap();
        assert_eq!(last["status"], "failed", "{failure:?}");
    }
}

#[tokio::test]
async fn dead_workers_job_failed_while_cloud_is_unreachable_reaches_it_once_back() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.run_one().await;
    claim_long_ago(&api, &job_id, Stage::ExecW).await;
    api.cloud.set_unreachable(true).await;
    worker.run().await;
    assert_eq!(job(&api, &job_id).await.status, JobStatus::Failed);
    api.cloud.set_unreachable(false).await;
    worker.run().await;
    assert_eq!(job_updates(&api).pop().unwrap()["status"], "failed");
}

#[tokio::test]
async fn cancelled_job_is_not_executed() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.run_one().await;
    let response = cancel_as(&api, &job_id, &cloud_user(&users[0]), "no").await;
    assert_eq!(response.status, 200, "{}", response.json());
    worker.run().await;
    let job = job(&api, &job_id).await;
    assert_eq!(
        (job.status, job.stage),
        (JobStatus::Cancelled, Stage::ExecQ)
    );
}

/// A hook that cancels the job as its owner would, from the worker's thread
fn cancels(api: &TestApi) -> impl Fn(&str) + Send + Sync + 'static {
    let jobs = api.jobs();
    let runtime = tokio::runtime::Handle::current();
    move |job_id| {
        runtime
            .block_on(jobs.mark_ended(job_id, |job| job.status = JobStatus::Cancelled))
            .expect("a cancellation");
    }
}

/// A hook that deletes the job while the worker has it
fn deletes(api: &TestApi) -> impl Fn(&str) + Send + Sync + 'static {
    let jobs = api.jobs();
    let runtime = tokio::runtime::Handle::current();
    move |job_id| {
        runtime.block_on(jobs.delete(job_id)).expect("a deletion");
    }
}

/// Reads the results after doing the given to the job
fn read_after(
    job_id: String,
    act: impl Fn(&str) + Send + Sync + 'static,
) -> devices::ResultsReader {
    Arc::new(move |path| {
        act(&job_id);
        results::read_job(path)
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn job_cancelled_while_it_postprocesses_stays_cancelled() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.dispatcher.devices[0].read_results = read_after(job_id.clone(), cancels(&api));
    worker.run().await;
    assert_eq!(job(&api, &job_id).await.status, JobStatus::Cancelled);
    assert!(
        job_updates(&api)
            .iter()
            .all(|update| update["status"] != "successful")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn job_cancelled_while_it_executes_stays_cancelled_if_the_execution_fails() {
    for timed_out in [false, true] {
        let (api, mut worker, users) = with_worker(1).await;
        let job_id = submit_timed(&api, &users[0], 0.2).await;
        let cancel = cancels(&api);
        if timed_out {
            worker.set(|settings| settings.max_execution_time = 1);
        }
        worker.hook(|hooks| {
            hooks.before_run = Some(Arc::new(move |job_id| {
                cancel(job_id);
                if timed_out {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                }
                Err(unexpected())
            }));
        });
        worker.run().await;
        assert_eq!(job(&api, &job_id).await.status, JobStatus::Cancelled);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn job_cancelled_while_it_executes_is_stopped() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    let cancel = cancels(&api);
    let has_run_to_its_end = Arc::new(AtomicBool::new(false));
    let has_ended = has_run_to_its_end.clone();
    worker.hook(|hooks| {
        hooks.before_run = Some(Arc::new(move |job_id| {
            cancel(job_id);
            // time enough for the worker to see it
            std::thread::sleep(std::time::Duration::from_millis(2500));
            Ok(())
        }));
        hooks.after_run = Some(Arc::new(move |_| {
            has_ended.store(true, Ordering::SeqCst);
            Ok(())
        }));
    });

    worker.run().await;

    assert_eq!(job(&api, &job_id).await.status, JobStatus::Cancelled);
    assert!(!has_run_to_its_end.load(Ordering::SeqCst));
}

#[tokio::test(flavor = "multi_thread")]
async fn job_deleted_as_a_stage_ends_leaves_the_worker_running() {
    for stage in ["preprocess", "execute", "postprocess"] {
        let (api, mut worker, users) = with_worker(1).await;
        let job_id = submit_timed(&api, &users[0], 0.2).await;
        let delete = deletes(&api);
        let hook: Hook = Arc::new(move |job_id| {
            delete(job_id);
            Ok(())
        });
        match stage {
            "preprocess" => worker.hook(|hooks| hooks.after_preprocess = Some(hook)),
            "execute" => worker.hook(|hooks| hooks.after_run = Some(hook)),
            _ => {
                worker.dispatcher.devices[0].read_results =
                    read_after(job_id.clone(), deletes(&api));
            }
        }
        worker.run().await;
        assert!(stored(&api).await.is_empty(), "{stage}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn job_deleted_while_it_postprocesses_leaves_the_worker_running() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.dispatcher.devices[0].read_results = read_after(job_id, deletes(&api));
    worker.run().await;
    assert!(stored(&api).await.is_empty());
    // and runs the next
    let next = submit_timed(&api, &users[0], 0.2).await;
    worker.dispatcher.devices[0].read_results = Arc::new(results::read_job);
    worker.run().await;
    assert_eq!(job(&api, &next).await.status, JobStatus::Successful);
}

#[tokio::test]
async fn job_deleted_before_a_sweep_fails_it_leaves_the_worker_running() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.run_one().await;
    claim_long_ago(&api, &job_id, Stage::ExecW).await;
    let device = worker.device();
    // as one deleted between the sweep's picking it and failing it
    api.jobs().delete(&job_id).await.expect("a deletion");
    let failed = jobs::stages::mark_job_failed(&device, &job_id, "timed out").await;
    assert!(matches!(failed, Err(jobs::JobError::NotFound(_))));
    jobs::upkeep::fail_overdue(&device).await.expect("a sweep");
    assert!(stored(&api).await.is_empty());
}

#[tokio::test]
async fn job_timed_out_in_execution_is_failed_once() {
    let (api, mut worker, users) = with_worker(1).await;
    submit_timed(&api, &users[0], 0.2).await;
    set_failure(&mut worker, Failure::ExecutionTimeout);
    worker.run().await;
    let failures: Vec<Value> = job_updates(&api)
        .into_iter()
        .filter(|update| update["status"] == "failed")
        .map(|update| update["failure_reason"].clone())
        .collect();
    assert_eq!(failures, [json!("timed out")]);
}

#[tokio::test]
async fn job_that_ended_is_not_failed_by_a_sweep_that_picked_it_before() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.run().await;
    let failed = jobs::stages::mark_job_failed(&worker.device(), &job_id, "timed out").await;
    assert!(failed.expect("a query").is_none());
    let job = job(&api, &job_id).await;
    assert_eq!(
        (job.status, job.failure_reason),
        (JobStatus::Successful, None)
    );
}

#[tokio::test]
async fn job_waiting_to_execute_past_the_limit_fails() {
    for (limit, status, reason) in [
        (
            60,
            JobStatus::Failed,
            Some("waited longer than 60 s to execute"),
        ),
        (0, JobStatus::Pending, None),
    ] {
        let (api, mut worker, users) = with_worker(1).await;
        let job_id = submit_timed(&api, &users[0], 0.2).await;
        worker.run_one().await;
        worker.set(|settings| settings.max_execution_queue_time = limit);
        // as if it was queued 61s ago
        set_updated_long_ago(&api, &job_id, 61).await;
        jobs::upkeep::fail_queued_too_long(&worker.device())
            .await
            .expect("a sweep");
        let job = job(&api, &job_id).await;
        assert_eq!(
            (job.status, job.failure_reason.as_deref()),
            (status, reason)
        );
    }
}

#[tokio::test]
async fn job_whose_worker_died_fails_after_its_time_limit() {
    for (limit, status) in [(600, JobStatus::Failed), (0, JobStatus::Executing)] {
        let (api, mut worker, users) = with_worker(1).await;
        let job_id = submit_timed(&api, &users[0], 0.2).await;
        worker.run_one().await;
        claim_long_ago(&api, &job_id, Stage::ExecW).await;
        worker.set(|settings| settings.max_execution_time = limit);
        jobs::upkeep::fail_overdue(&worker.device())
            .await
            .expect("a sweep");
        assert_eq!(job(&api, &job_id).await.status, status);
    }
}

/// The job's uploaded file and its log file
fn job_files(worker: &TestWorker, job_id: &str) -> [std::path::PathBuf; 2] {
    let settings = worker.device().settings;
    [
        settings.job_upload_pool().join(job_id),
        settings.log_file_pool().join(format!("{job_id}.npz")),
    ]
}

/// The folders under the executor's data, at any depth, that hold files
fn experiment_folders(worker: &TestWorker) -> std::collections::BTreeSet<std::path::PathBuf> {
    /// Adds every file under the folder
    fn walk(folder: &std::path::Path, found: &mut std::collections::BTreeSet<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if let Some(folder) = path.parent() {
                found.insert(folder.to_owned());
            }
        }
    }
    let data = worker.device().settings.executor_data_dir();
    let mut found = std::collections::BTreeSet::new();
    walk(&data, &mut found);
    found.remove(&data);
    found
}

#[tokio::test]
async fn files_of_an_expired_job_are_deleted() {
    let (api, mut worker, users) = with_worker(1).await;
    let before = experiment_folders(&worker);
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.run().await;
    let files = job_files(&worker, &job_id);
    assert!(files.iter().all(|file| file.exists()));
    let folders: Vec<_> = experiment_folders(&worker)
        .difference(&before)
        .cloned()
        .collect();
    assert!(!folders.is_empty());

    worker.set(|settings| settings.jobs_store_ttl = 1.0);
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    submit_timed(&api, &users[0], 0.2).await;
    worker.run().await;

    assert!(files.iter().all(|file| !file.exists()));
    assert!(folders.iter().all(|folder| !folder.exists()));
}

#[tokio::test]
async fn job_at_a_stage_without_a_time_limit_outlives_the_store_ttl() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.run_one().await;
    claim_long_ago(&api, &job_id, Stage::ExecW).await;
    worker.set(|settings| {
        settings.max_execution_time = 0;
        settings.jobs_store_ttl = 1.0;
    });
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    submit_timed(&api, &users[0], 0.2).await;
    worker.run().await;
    assert!(stored(&api).await.iter().any(|job| job.job_id == job_id));
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_workers_are_woken_for_a_new_job() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let mut stops = Vec::new();
    let mut threads = Vec::new();
    for is_heavy in [true, false] {
        let pool = circuits::CircuitPool::new(1).unwrap();
        let (mut device, _) = resources(&api, &pool).await;
        device.settings.max_worker_wait_time = 60.0;
        let mut dispatcher =
            qrace_runner::cli::worker::Dispatcher::new(vec![device], is_heavy, !is_heavy, pool);
        let mut scheduler = scheduler::Scheduler::default();
        stops.push(scheduler.stop_handle());
        threads.push(tokio::spawn(async move {
            scheduler
                .run(&mut dispatcher, false, None)
                .await
                .expect("a run");
        }));
    }
    // until both wait
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let job_id = submit_timed(&api, &user, 0.2).await;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while matches!(
        job(&api, &job_id).await.status,
        JobStatus::Pending | JobStatus::Executing
    ) {
        assert!(std::time::Instant::now() < deadline, "the job did not end");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    for stop in stops {
        stop.stop();
    }
    for thread in threads {
        thread.await.unwrap();
    }
    assert_eq!(job(&api, &job_id).await.status, JobStatus::Successful);
}

#[tokio::test]
async fn cancel_of_a_job_that_ends_meanwhile_is_refused() {
    let (api, mut worker, users) = with_worker(1).await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    worker.run().await;
    let response = cancel_as(&api, &job_id, &cloud_user(&users[0]), "no").await;
    assert_eq!(response.status, 406, "{}", response.json());
    assert_eq!(job(&api, &job_id).await.status, JobStatus::Successful);
}
