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

//! The user routes

use chrono::{TimeDelta, Utc};
use qrace_runner::services::access;
use qrace_runner::services::jobs::JobStatus;
use serde_json::json;

use crate::utils::runner::*;
use crate::utils::workers::*;

/// Deletes the user, as an admin does
async fn erase(api: &TestApi, user_id: &str) -> Response {
    api.admin("DELETE", &format!("/users/{user_id}")).await
}

#[tokio::test]
async fn token_for_another_user_is_refused() {
    let api = TestApi::start().await;
    let user = api.new_user().await;

    let body = json!({"user_id": uuid4(), "job_id": uuid4()});
    let response = api.json("/token", &cloud_user(&user), &body).await;

    assert_eq!(response.both(), (403, json!({"detail": "Forbidden"})));
}

#[tokio::test]
async fn token_creates_an_unknown_user() {
    let api = TestApi::start().await;
    let user = uuid4();

    api.token(&user, &uuid4()).await;

    assert!(api.user(&user).await.is_some());
}

/// The claims that the token carries
fn claims(token: &str) -> serde_json::Value {
    use base64::Engine;
    let payload = token.split('.').nth(1).expect("a payload");
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .expect("base64");
    serde_json::from_slice(&payload).expect("claims")
}

#[tokio::test]
async fn token_is_the_job_jwt_encrypted_for_cloud() {
    let api = TestApi::start().await;
    let (user, job) = (uuid4(), uuid4());
    let body = json!({"user_id": user, "job_id": job});

    let response = api.json("/token", &cloud_user(&user), &body).await;

    let token = decrypt_token(response.json()["access_token"].as_str().unwrap());
    assert_eq!(response.json()["token_type"], "bearer");
    assert!(access::tokens::decode(&token, JWT_SECRET).is_ok());
    let claims = claims(&token);
    assert_eq!(
        (claims["sub"].as_str(), claims["job"].as_str()),
        (Some(&*user), Some(&*job))
    );
}

#[tokio::test]
async fn token_says_whether_the_job_may_be_pulse_level() {
    let api = TestApi::start().await;
    for (said, expected) in [(None, false), (Some(false), false), (Some(true), true)] {
        let user = uuid4();
        let mut body = json!({"user_id": user, "job_id": uuid4()});
        if let Some(said) = said {
            body["is_pulse_allowed"] = json!(said);
        }

        let response = api.json("/token", &cloud_user(&user), &body).await;

        let token = decrypt_token(response.json()["access_token"].as_str().unwrap());
        assert_eq!(claims(&token)["pulse"], json!(expected));
    }
}

/// An API with a worker, and two users
async fn with_worker() -> (TestApi, TestWorker, [String; 2]) {
    let api = TestApi::start().await;
    let worker = TestWorker::start(&api).await;
    let users = [api.new_user().await, api.new_user().await];
    (api, worker, users)
}

/// Books two slots for the first user and one for the second, and submits jobs of both
async fn book_and_submit(
    api: &TestApi,
    worker: &TestWorker,
    users: &[String; 2],
) -> Vec<(String, String)> {
    worker.start_booking(api, &users[0], 120.0).await;
    for (user, starts_in) in [(&users[0], 180.0), (&users[1], 480.0)] {
        assert_eq!(api.book(user, starts_in, 120.0).await.status, 200);
    }
    let mut jobs = Vec::new();
    for (index, duration) in [14.0, 6.0, 14.0].into_iter().enumerate() {
        let user = &users[index % 2];
        jobs.push((user.clone(), submit_timed(api, user, duration).await));
    }
    jobs
}

/// The jobs of a removed user are cancelled, the other's run
#[tokio::test]
async fn admin_remove_user() {
    let (api, mut worker, users) = with_worker().await;
    let jobs = book_and_submit(&api, &worker, &users).await;

    let response = erase(&api, &users[0]).await;
    assert_eq!(
        response.both(),
        (200, json!({"status": "success", "detail": "User deleted"}))
    );
    assert!(api.user(&users[0]).await.is_none());

    worker.run_until_done().await;
    for (user, job_id) in jobs {
        let job = api.jobs().get_one(&job_id).await.unwrap();
        if user == users[0] {
            assert_eq!(job.status, JobStatus::Cancelled);
            assert_eq!(
                job.cancellation_reason.as_deref(),
                Some("Cancelled on user deletion")
            );
        } else {
            assert_eq!(job.status, JobStatus::Successful);
        }
    }
}

#[tokio::test]
async fn removing_a_user_cancels_executing_jobs() {
    let (api, mut worker, users) = with_worker().await;
    let job_id = submit_timed(&api, &users[0], 0.2).await;
    // preprocessed and executed, waiting for postprocessing
    worker.run_one().await;
    worker.run_one().await;
    let status = |job_id: &str| {
        let jobs = api.jobs();
        let job_id = job_id.to_owned();
        async move { jobs.get_one(&job_id).await.unwrap().status }
    };
    assert_eq!(status(&job_id).await, JobStatus::Executing);
    assert_eq!(erase(&api, &users[0]).await.status, 200);
    assert_eq!(status(&job_id).await, JobStatus::Cancelled);
}

#[tokio::test]
async fn removing_a_user_during_booking_releases_the_waitlist() {
    let (api, mut worker, users) = with_worker().await;
    worker.start_booking(&api, &users[0], 600.0).await;
    let job_id = submit_timed(&api, &users[1], 0.2).await;
    worker.run().await;
    assert_eq!(erase(&api, &users[0]).await.status, 200);
    worker.run().await;
    let job = api.jobs().get_one(&job_id).await.unwrap();
    assert_eq!(job.status, JobStatus::Successful);
}

#[tokio::test]
async fn non_admin_remove_user() {
    let (api, mut worker, users) = with_worker().await;
    let jobs = book_and_submit(&api, &worker, &users).await;
    for user in &users {
        let response = api
            .cloud("DELETE", &format!("/users/{}", users[0]), &cloud_user(user))
            .await;
        assert_eq!(response.both(), (403, json!({"detail": "Forbidden"})));
    }
    assert!(api.user(&users[0]).await.is_some());
    worker.run_until_done().await;
    for (_, job_id) in jobs {
        let job = api.jobs().get_one(&job_id).await.unwrap();
        assert_eq!(job.status, JobStatus::Successful);
    }
}

#[tokio::test]
async fn erasing_a_user_deletes_their_bookings_that_have_not_ended() {
    let api = TestApi::start().await;
    let (user, other) = (api.new_user().await, api.new_user().await);
    let now = Utc::now();
    let hours = TimeDelta::hours;
    api.insert_booking(&user, now - hours(1), now + hours(1))
        .await;
    api.insert_booking(&user, now + hours(1), now + hours(2))
        .await;
    let others = api
        .insert_booking(&other, now + hours(2), now + hours(3))
        .await;

    let response = erase(&api, &user).await;

    assert_eq!(
        response.json(),
        json!({"status": "success", "detail": "User deleted"})
    );
    let ids: Vec<_> = api
        .stored_bookings()
        .await
        .into_iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(ids, [others]);
}

#[tokio::test]
async fn erasing_a_user_keeps_their_ended_bookings_without_them() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let now = Utc::now();
    let ended = api
        .insert_booking(&user, now - TimeDelta::hours(2), now - TimeDelta::hours(1))
        .await;

    erase(&api, &user).await;

    let stored: Vec<_> = api
        .stored_bookings()
        .await
        .into_iter()
        .map(|booking| (booking.id, booking.user_id))
        .collect();
    assert_eq!(stored, [(ended, None)]);
}

#[tokio::test]
async fn erasing_a_user_clears_them_from_the_column_and_the_data_of_their_jobs() {
    let api = TestApi::start().await;
    let (user, other) = (api.new_user().await, api.new_user().await);
    let ended = api.insert_job(&user, JobStatus::Successful).await;
    let pending = api.insert_job(&user, JobStatus::Pending).await;
    let others = api.insert_job(&other, JobStatus::Successful).await;

    erase(&api, &user).await;

    for (job, expected) in [
        (ended, None),
        (pending, None),
        (others, Some(other.clone())),
    ] {
        let stored = api.jobs().get_one(&job.job_id).await.unwrap();
        assert_eq!(stored.user_id, expected);
        let found = api
            .jobs()
            .find(expected.as_deref(), None, 0, None)
            .await
            .unwrap();
        assert!(expected.is_none() || found.iter().any(|j| j.job_id == job.job_id));
    }
    assert!(
        api.jobs()
            .find(Some(&user), None, 0, None)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn erasing_a_user_again_succeeds_and_clears_the_jobs_left_with_them() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    erase(&api, &user).await;
    let job = api.insert_job(&user, JobStatus::Successful).await;

    let response = erase(&api, &user).await;

    assert_eq!(
        response.json(),
        json!({"status": "success", "detail": "User deleted"})
    );
    assert_eq!(api.jobs().get_one(&job.job_id).await.unwrap().user_id, None);
}

#[tokio::test]
async fn erasing_a_user_works_while_the_device_is_offline() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let now = Utc::now();
    api.insert_booking(&user, now + TimeDelta::hours(1), now + TimeDelta::hours(2))
        .await;
    api.switch_off().await;

    let response = erase(&api, &user).await;

    assert_eq!(
        response.json(),
        json!({"status": "success", "detail": "User deleted"})
    );
    assert!(api.stored_bookings().await.is_empty());
    assert!(api.user(&user).await.is_none());
}
