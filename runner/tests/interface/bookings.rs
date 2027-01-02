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

//! The booking routes

use std::sync::Arc;

use chrono::{DateTime, Days, NaiveTime, SecondsFormat, TimeDelta, Utc};
use qrace_runner::http::Api;
use qrace_runner::services::jobs::JobStatus;
use serde_json::{Value, json};

use crate::utils::cloud;
use crate::utils::runner::*;
use crate::utils::workers::*;

const VALID: [(f64, f64); 3] = [(0.0, 3.0), (3.0, 5.0), (8.0, 120.0)];

/// Cancels the booking, as the user or as an admin
async fn cancel(api: &TestApi, user: &str, id: &str, is_admin: bool) -> Response {
    let from = Cloud {
        is_admin: is_admin.then(|| "True".to_owned()),
        ..cloud_user(user)
    };
    api.cloud("POST", &format!("/bookings/{id}/cancel"), &from)
        .await
}

/// Moves the booking to the times, as the user, who has leave to calibrate, or as an admin
async fn change(
    api: &TestApi,
    (user, is_admin): (&str, bool),
    id: &str,
    (start, end): (DateTime<Utc>, DateTime<Utc>),
) -> Response {
    let from = Cloud {
        is_admin: is_admin.then(|| "True".to_owned()),
        ..cloud_calibrator(user)
    };
    let body = json!({"start_utc": start.to_rfc3339(), "end_utc": end.to_rfc3339()});
    api.send_json("PUT", &format!("/bookings/{id}"), &from, &body)
        .await
}

/// The API of a device whose laboratory lets users calibrate it
async fn calibratable() -> TestApi {
    TestApi::with(0, |_| {
        vec![("IS_CLOUD_CALIBRATION_ALLOWED", "true".to_owned())]
    })
    .await
}

/// The start of the day that many days from now
fn midnight(days: u64) -> DateTime<Utc> {
    (Utc::now() + Days::new(days))
        .date_naive()
        .and_time(NaiveTime::MIN)
        .and_utc()
}

#[tokio::test]
async fn create_booking() {
    for (starts_in, duration) in VALID {
        let api = TestApi::start().await;
        let user = api.new_user().await;

        // a moment later than now, as the request takes one to be made
        let response = api.book(&user, starts_in, duration).await;

        assert_eq!(response.status, 200, "{}", response.json());
        assert_ne!(response.json()["id"], "");
        assert_eq!(response.json()["user_id"], user);
        assert_eq!(response.json()["total_duration"], json!(duration));
    }
}

#[tokio::test]
async fn a_booking_for_a_project_says_so_and_stays_for_it_when_it_is_moved() {
    let api = TestApi::start().await;
    let user = api.new_user().await;

    let booked = api.book_for((&user, "p1"), 600.0, 600.0).await;
    let id = booked.json()["id"].as_str().unwrap().to_owned();
    let start = Utc::now() + seconds(3000.0);
    let times = (start, start + seconds(600.0));
    let moved = change(&api, (&user, false), &id, times).await;
    let own = api.book(&api.new_user().await, 600.0, 600.0).await;

    for response in [&booked, &moved] {
        assert_eq!(response.status, 200, "{}", response.json());
        assert_eq!(response.json()["scope"], "project");
        assert_eq!(response.json()["project_id"], "p1");
    }
    assert_eq!(own.json()["scope"], "individual");
    assert_eq!(own.json()["project_id"], Value::Null);
}

#[tokio::test]
async fn a_scope_without_its_project_and_a_project_without_its_scope_are_refused() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let start = Utc::now() + seconds(600.0);
    for (scope, field) in [
        (json!({"scope": "project"}), "project_id"),
        (json!({"scope": "everyone", "project_id": "p1"}), "scope"),
        (json!({"project_id": "p1"}), "project_id"),
    ] {
        let mut body = json!({
            "start_utc": start.to_rfc3339(), "end_utc": (start + seconds(600.0)).to_rfc3339()
        });
        let fields = scope.as_object().unwrap().clone();
        body.as_object_mut().unwrap().extend(fields);

        let response = api.json("/bookings", &cloud_user(&user), &body).await;

        assert_eq!(response.status, 422, "{scope}");
        let places = response.detail().to_string();
        assert!(
            places.contains(&format!("[\"body\",\"{field}\"]")),
            "{places}"
        );
    }
    assert!(api.stored_bookings().await.is_empty());
}

#[tokio::test]
async fn create_invalid_booking() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    for (starts_in, duration, message) in [
        (-120.0, 1800.0, "is in the past"),
        (
            120.0,
            1.0,
            "duration is too short compared to the minimum of 2.0 seconds",
        ),
        (
            10.0,
            7000.0,
            "duration is beyond the limit of 3600.0 seconds",
        ),
        (10.0, -180.0, "comes earlier than start_utc"),
    ] {
        let response = api.book(&user, starts_in, duration).await;

        assert_eq!(response.status, 422);
        assert!(response.detail().to_string().contains(message), "{message}");
    }
}

/// The booking's time as Python writes it without its timezone
fn naive(value: &Value) -> String {
    let time = DateTime::parse_from_rfc3339(value.as_str().unwrap()).unwrap();
    let text = time.format("%Y-%m-%d %H:%M:%S%.6f").to_string();
    text.strip_suffix(".000000").unwrap_or(&text).to_owned()
}

#[tokio::test]
async fn create_conflicting_booking() {
    for (starts_in, duration) in VALID {
        let api = TestApi::start().await;
        let user = api.new_user().await;
        // later than now, as two requests may take longer than the second's grace
        let starts_in = starts_in + 60.0;
        let first = api.book(&user, starts_in, duration).await.json();

        let response = api.book(&user, starts_in, duration + 10.0).await;

        let detail = format!(
            "booking conflicts with another booking at {} to {}",
            naive(&first["start_utc"]),
            naive(&first["end_utc"])
        );
        assert_eq!(response.both(), (409, json!({"detail": detail})));
    }
}

#[tokio::test]
async fn create_too_many_booking() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let day = midnight(1);
    let expected = format!(
        "you have exceeded the maximum 2 bookings per day for {}-{}",
        day.format("%Y-%m-%d %H:%M:%S+00:00"),
        (day + Days::new(1)).format("%Y-%m-%d %H:%M:%S+00:00"),
    );

    for hour in 0..3 {
        let start = day + TimeDelta::hours(hour);
        let response = api
            .book_at(&user, start, start + TimeDelta::minutes(10))
            .await;

        if hour < 2 {
            assert_eq!(response.status, 200);
        } else {
            assert_eq!(response.both(), (400, json!({"detail": expected})));
        }
    }
}

#[tokio::test]
async fn unauthenticated_create_booking() {
    let api = TestApi::start().await;
    let bearer = [("authorization".to_owned(), "Bearer token".to_owned())];
    let body = json!({"start_utc": Utc::now(), "end_utc": Utc::now()}).to_string();
    for headers in [&bearer[..], &[]] {
        let mut headers = headers.to_vec();
        headers.push(("content-type".to_owned(), "application/json".to_owned()));

        let response = api.send("POST", "/bookings", &headers, body.clone()).await;

        let expected = json!({"detail": "user not authenticated"});
        assert_eq!(response.both(), (401, expected));
    }
}

#[tokio::test]
async fn view_bookings() {
    let api = TestApi::start().await;
    let users = [api.new_user().await, api.new_user().await];
    let mut all = Vec::new();
    for index in 0..4 {
        let start = midnight(1) + TimeDelta::hours(index as i64);
        let user = &users[index % 2];
        let response = api
            .book_at(user, start, start + TimeDelta::minutes(10))
            .await;
        all.push(response.json());
    }
    let start = |index: usize| all[index]["start_utc"].as_str().unwrap().to_owned();
    let of = |records: &[Value], user: &str| -> Vec<Value> {
        records
            .iter()
            .filter(|r| r["user_id"] == user)
            .cloned()
            .collect()
    };
    let sorted = |records: &[Value], field: &str, is_descending: bool| {
        let mut records = records.to_vec();
        records.sort_by_key(|record| record[field].as_str().unwrap().to_owned());
        if is_descending {
            records.reverse();
        }
        records
    };
    let (first, second) = (&users[0], &users[1]);
    // while the second one runs
    let running = (midnight(1) + TimeDelta::minutes(65)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let cases = [
        (String::new(), all.clone()),
        (
            "sort=-start_utc".to_owned(),
            sorted(&all, "start_utc", true),
        ),
        (format!("min_start_utc={}", start(1)), all[1..].to_vec()),
        (format!("min_start_utc={}", start(2)), all[2..].to_vec()),
        (
            format!("min_start_utc={}&user_id={first}", start(2)),
            of(&all[2..], first),
        ),
        (format!("max_start_utc={}", start(1)), all[..2].to_vec()),
        (
            format!("max_start_utc={}&sort=user_id", start(1)),
            sorted(&all[..2], "user_id", false),
        ),
        (
            format!("max_start_utc={}&user_id={second}", start(1)),
            of(&all[..2], second),
        ),
        (format!("min_end_utc={running}"), all[1..].to_vec()),
        (
            format!("min_end_utc={running}&max_start_utc={running}"),
            all[1..2].to_vec(),
        ),
        (format!("user_id={second}"), of(&all, second)),
        (
            format!("min_start_utc={0}&max_start_utc={0}", start(1)),
            all[1..2].to_vec(),
        ),
    ];

    for (skip, limit) in [(0, None), (0, Some(1)), (1, Some(2))] {
        for user in &users {
            for (filters, records) in &cases {
                let mut path = format!("/bookings?skip={skip}&{filters}");
                if let Some(limit) = limit {
                    path += &format!("&limit={limit}");
                }

                let response = api.get(&path, user).await;

                let data: Vec<_> = records
                    .iter()
                    .skip(skip)
                    .take(limit.unwrap_or(10))
                    .collect();
                let expected = json!({"skip": skip, "limit": limit, "data": data});
                assert_eq!(response.both(), (200, expected), "{path}");
            }
        }
    }
}

#[tokio::test]
async fn view_bookings_sorted_by_other_than_a_column() {
    let api = TestApi::start().await;
    for field in ["metadata", "model_config", "no_such_field"] {
        for sort in [field.to_owned(), format!("-{field}")] {
            let response = api.get(&format!("/bookings?sort={sort}"), &uuid4()).await;

            let detail = format!("field {field} does not exist");
            assert_eq!(response.both(), (400, json!({"detail": detail})));
        }
    }
}

#[tokio::test]
async fn unauthenticated_view_bookings() {
    let api = TestApi::start().await;
    let bearer = [("authorization".to_owned(), "Bearer token".to_owned())];
    for path in ["/bookings", "/bookings/config"] {
        for headers in [&bearer[..], &[]] {
            let response = api.send("GET", path, headers, "").await;

            let expected = json!({"detail": "user not authenticated"});
            assert_eq!(response.both(), (401, expected), "{path}");
        }
    }
}

#[tokio::test]
async fn view_bookings_config() {
    let api = TestApi::start().await;
    let user = api.new_user().await;

    let response = api.get("/bookings/config", &user).await;

    let expected = json!({
        "max_time_slot_length": 3600.0, "min_time_slot_length": 2.0,
        "max_slots_per_day": 2, "max_idle_time": 1, "is_calibration_allowed": false
    });
    assert_eq!(response.both(), (200, expected));
}

#[tokio::test]
async fn unauthenticated_view_bookings_configs() {
    let api = TestApi::start().await;

    let response = api.anonymous("GET", "/bookings/config").await;

    assert_eq!(response.status, 401);
}

#[tokio::test]
async fn cancel_future_booking() {
    let api = TestApi::start().await;
    let mut worker = TestWorker::start(&api).await;
    let booker = api.new_user().await;
    let users = [api.new_user().await, booker.clone(), api.new_user().await];
    assert_eq!(api.book(&booker, 60.0, 180.0).await.status, 200);
    let booking = api.stored_bookings().await[0].id.clone();

    let response = cancel(&api, &booker, &booking, false).await;
    let detail = format!("Booking of id {booking} cancelled");
    assert_eq!(
        response.both(),
        (200, json!({"status": "success", "detail": detail}))
    );

    // as the booking would have started
    worker.pass(61).await;
    let mut jobs = Vec::new();
    for (index, duration) in [14.0, 60.0, 24.0, 30.0].into_iter().enumerate() {
        jobs.push(submit_timed(&api, &users[index % 3], duration).await);
    }
    worker.run().await;

    let mut stored = stored_jobs(&api.jobs()).await;
    assert!(stored.iter().all(|job| job.status == JobStatus::Successful));
    stored.sort_by_key(|job| {
        let stamps = job.timestamps.as_ref().unwrap();
        stamps.execution.as_ref().unwrap().started.clone()
    });
    let order: Vec<_> = stored.into_iter().map(|job| job.job_id).collect();
    assert_eq!(order, jobs);
}

#[tokio::test]
async fn cancel_future_booking_new_cloud_user() {
    let api = TestApi::start().await;
    let booker = uuid4();
    let booking = api.book(&booker, 20.0, 3.0).await.json();
    let id = booking["id"].as_str().unwrap();

    let response = cancel(&api, &booker, id, false).await;

    let expected = json!({"status": "success", "detail": format!("Booking of id {id} cancelled")});
    assert_eq!(response.both(), (200, expected));
}

#[tokio::test]
async fn admin_cancel_future_booking() {
    let api = TestApi::start().await;
    let (first, second) = (api.new_user().await, api.new_user().await);
    let booking = api.book(&first, 20.0, 3.0).await.json();
    let id = booking["id"].as_str().unwrap();

    let refused = cancel(&api, &second, id, false).await;
    let response = cancel(&api, &second, id, true).await;

    assert_eq!(refused.status, 404);
    assert!(refused.detail().to_string().contains("not found"));
    assert_eq!(response.status, 200);
}

#[tokio::test]
async fn an_admin_changes_only_their_bookings_where_the_laboratory_administers() {
    let refusal = [("IS_CLOUD_ADMIN_ALLOWED", "false".to_owned())];
    let api = TestApi::with(0, |_| refusal.to_vec()).await;
    let (admin, other) = (api.new_user().await, api.new_user().await);
    let own = api.book(&admin, 20.0, 3.0).await.json();
    let of_other = api.book(&other, 30.0, 3.0).await.json();

    let refused = cancel(&api, &admin, of_other["id"].as_str().unwrap(), true).await;
    let response = cancel(&api, &admin, own["id"].as_str().unwrap(), true).await;

    assert_eq!(refused.status, 404);
    assert_eq!(response.status, 200);
}

#[tokio::test]
async fn booking_may_start_as_another_ends() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let start = midnight(1) + TimeDelta::hours(1);
    let end = start + TimeDelta::minutes(10);

    let first = api.book_at(&user, start, end).await;
    let second = api.book_at(&user, end, end + TimeDelta::minutes(10)).await;

    assert_eq!((first.status.as_u16(), second.status.as_u16()), (200, 200));
}

/// MAX_SLOTS_PER_DAY counts the user's bookings that overlap the day a booking starts
#[tokio::test]
async fn booking_across_midnight_counts_toward_both_days() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let day = midnight(2);
    let minutes = TimeDelta::minutes;

    let crossing = api.book_at(&user, day - minutes(5), day + minutes(5)).await;
    let second = api
        .book_at(&user, day + minutes(60), day + minutes(70))
        .await;
    let third = api
        .book_at(&user, day + minutes(120), day + minutes(130))
        .await;

    assert_eq!(crossing.status, 200);
    assert_eq!(second.status, 200);
    assert_eq!(third.status, 400);
}

#[tokio::test]
async fn max_slots_per_day_is_per_user() {
    let api = TestApi::start().await;
    let (first, second) = (api.new_user().await, api.new_user().await);
    let day = midnight(3);
    for hour in 0..2 {
        let start = day + TimeDelta::hours(hour);
        let response = api
            .book_at(&first, start, start + TimeDelta::minutes(10))
            .await;
        assert_eq!(response.status, 200);
    }

    let start = day + TimeDelta::hours(20);
    let response = api
        .book_at(&second, start, start + TimeDelta::minutes(10))
        .await;

    assert_eq!(response.status, 200);
}

#[tokio::test]
async fn past_bookings_are_deleted_after_their_days_if_these_are_set() {
    let api = TestApi::start().await;
    let mut worker = TestWorker::start(&api).await;
    let user = api.new_user().await;
    let (now, days) = (Utc::now(), TimeDelta::days);
    for ago in [3, 1] {
        let start = now - days(ago) - TimeDelta::hours(1);
        api.insert_booking(&user, start, start + TimeDelta::minutes(5))
            .await;
    }
    let coming = api
        .insert_booking(&user, now + days(1), now + days(2))
        .await;

    worker.run().await;
    assert_eq!(api.stored_bookings().await.len(), 3);
    worker.set(|settings| settings.past_booking_days = Some(2));
    worker.run().await;
    assert_eq!(api.stored_bookings().await.len(), 2);
    worker.set(|settings| settings.past_booking_days = Some(1));
    worker.run().await;

    let kept = api.stored_bookings().await;
    assert_eq!((kept.len(), &kept[0].id), (1, &coming));
}

/// QRACE_RUNNER_CURRENT_DATE stands in for now, so a time before it is in the past
#[tokio::test]
async fn bookings_are_validated_against_runner_current_date() {
    let folder = tempfile::tempdir().unwrap();
    let mock = cloud::MockCloud::start().await;
    let current = [("CURRENT_DATE", "2025-10-01T00:00:00Z")];
    let devices = settings(folder.path(), DEVICES[0], &mock.url, &current);
    let mut api = TestApi::start().await;
    api.router = Api::start(&devices).await.unwrap().router();
    let now: DateTime<Utc> = current[0].1.parse().unwrap();
    let user = uuid4();
    let hour = TimeDelta::hours(1);
    let minutes = TimeDelta::minutes;

    let after = api
        .book_at(&user, now + hour, now + hour + minutes(10))
        .await;
    let before = api.book_at(&user, now - hour, now - minutes(50)).await;

    assert_eq!((after.status.as_u16(), before.status.as_u16()), (200, 422));
}

#[tokio::test]
async fn cloud_admin_new_to_the_device_cancels_booking() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let booking = api.book(&user, 20.0, 3.0).await.json();

    let response = cancel(&api, &uuid4(), booking["id"].as_str().unwrap(), true).await;

    assert_eq!(response.status, 200);
}

#[tokio::test]
async fn cancel_active_booking() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let now = Utc::now();
    let id = api
        .insert_booking(&user, now, now + TimeDelta::minutes(5))
        .await;

    let response = cancel(&api, &user, &id, false).await;

    let detail = format!("the booking of id {id} is already active");
    assert_eq!(response.both(), (400, json!({"detail": detail})));
}

#[tokio::test]
async fn a_booking_for_calibration_waits_for_approval_and_again_once_it_is_moved() {
    let api = calibratable().await;
    let user = api.new_user().await;
    let task_types = json!(["ordinary", "calibration"]);

    let booked = api
        .book_to(&user, &["ordinary", "calibration"], 600.0, 600.0)
        .await;
    let id = booked.json()["id"].as_str().unwrap().to_owned();
    let path = format!("/bookings/{id}/approve");
    let by_user = api.cloud("POST", &path, &cloud_calibrator(&user)).await;
    let by_admin = api.approve(&booked.json()).await;
    let again = api.approve(&booked.json()).await;
    let approved = api.get("/bookings", &user).await.json()["data"][0].clone();
    let start = Utc::now() + seconds(3000.0);
    let times = (start, start + seconds(600.0));
    let moved = change(&api, (&user, false), &id, times).await;
    let unseen = api.approve(&booked.json()).await;
    let seen = api.approve(&moved.json()).await;

    assert_eq!(unseen.status, 404);
    assert_eq!(seen.status, 200);
    assert_eq!(booked.json()["status"], "pending");
    assert_eq!(booked.json()["task_types"], task_types);
    assert_eq!(by_user.status, 403);
    assert_eq!(by_admin.status, 200);
    assert_eq!(again.status, 200);
    assert_eq!(approved["status"], "approved");
    assert_eq!(moved.json()["status"], "pending", "{}", moved.json());
    assert_eq!(moved.json()["task_types"], task_types);
}

#[tokio::test]
async fn nobody_books_to_calibrate_without_leave_of_the_cloud_and_the_laboratory() {
    let body = |start: DateTime<Utc>| {
        json!({
            "start_utc": start.to_rfc3339(), "end_utc": (start + seconds(600.0)).to_rfc3339(),
            "task_types": ["calibration"],
        })
    };
    let body = body(Utc::now() + seconds(600.0));
    for (api, from, reason) in [
        (calibratable().await, cloud_user("u1"), "no leave"),
        (TestApi::start().await, cloud_calibrator("u1"), "no user"),
    ] {
        let refused = api.json("/bookings", &from, &body).await;

        assert_eq!(refused.status, 403, "{}", refused.json());
        assert!(refused.detail().to_string().contains(reason));
    }
    let api = calibratable().await;
    let mut headers = cloud_user("u1").headers("POST", "/bookings");
    headers.push(("x-qrace-is-calibrator".to_owned(), "True".to_owned()));
    headers.push(("content-type".to_owned(), "application/json".to_owned()));

    let unsigned = api
        .send("POST", "/bookings", &headers, body.to_string())
        .await;

    assert_eq!(unsigned.status, 401);
}

#[tokio::test]
async fn a_booking_to_calibrate_stays_as_it_is_once_leave_or_the_laboratory_is_against_it() {
    let allowed = calibratable().await;
    let strict = TestApi::start().await;
    for (api, reason) in [(&allowed, "no leave"), (&strict, "no user")] {
        let user = api.new_user().await;
        let start = Utc::now() + seconds(600.0);
        let id = api
            .insert_pending(&user, start, start + seconds(600.0))
            .await;
        let booking = api.get("/bookings", &user).await.json()["data"][0].clone();
        let times = json!({"start_utc": booking["start_utc"], "end_utc": booking["end_utc"]});
        let path = format!("/bookings/{id}");

        let moved = api
            .send_json("PUT", &path, &cloud_user(&user), &times)
            .await;

        assert_eq!(moved.status, 403);
        let detail = moved.json()["detail"].to_string();
        assert!(detail.contains(reason), "{detail}");
        let approved = api.approve(&booking).await.status;
        assert_eq!(approved == 200, reason == "no leave");
    }
}

#[tokio::test]
async fn a_booking_is_for_tasks_that_there_are() {
    let api = calibratable().await;
    let user = api.new_user().await;
    for task_types in [&[][..], &["other"], &["calibration", "other"]] {
        let response = api.book_to(&user, task_types, 600.0, 600.0).await;

        assert_eq!(response.status, 422, "{task_types:?}");
    }
}

#[tokio::test]
async fn only_a_booking_that_waits_for_approval_is_declined() {
    let api = calibratable().await;
    let user = api.new_user().await;
    let approved = api
        .book_approved(&user, &["calibration"], 600.0, 600.0)
        .await;
    let booked = api.book_to(&user, &["calibration"], 1800.0, 600.0).await;
    let pending = booked.json()["id"].as_str().unwrap().to_owned();
    let decline = async |id: &str| {
        let path = format!("/bookings/{id}/decline");
        api.admin("POST", &path).await.status
    };

    assert_eq!(decline(&approved).await, 404);
    assert_eq!(decline(&pending).await, 200);
    assert_eq!(decline(&pending).await, 404);

    let left = api.stored_bookings().await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, approved);
}

#[tokio::test]
async fn an_admin_cancels_a_booking_for_calibration_that_is_under_way() {
    let api = calibratable().await;
    let user = api.new_user().await;
    let id = api.book_approved(&user, &["calibration"], 1.0, 600.0).await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;

    let by_user = cancel(&api, &user, &id, false).await;
    let by_admin = cancel(&api, "admin", &id, true).await;

    assert_eq!(by_user.status, 400);
    assert_eq!(by_admin.status, 200);
    assert!(api.stored_bookings().await.is_empty());
}

#[tokio::test]
async fn leave_that_is_taken_back_ends_the_bookings_to_calibrate() {
    let api = calibratable().await;
    let (user, other) = (api.new_user().await, api.new_user().await);
    api.book_approved(&user, &["calibration"], 1.0, 300.0).await;
    let ordinary = api.book(&user, 600.0, 300.0).await;
    let of_other = api.book_to(&other, &["calibration"], 1200.0, 300.0).await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;

    let path = format!("/users/{user}/calibration");
    let by_user = api.cloud("DELETE", &path, &cloud_user(&user)).await;
    let by_admin = api.admin("DELETE", &path).await;

    assert_eq!(by_user.status, 403);
    assert_eq!(by_admin.status, 200);
    let mut left: Vec<Value> = Vec::new();
    for booking in api.stored_bookings().await {
        left.push(booking.id.into());
    }
    left.sort_by_key(Value::to_string);
    let mut expected = vec![ordinary.json()["id"].clone(), of_other.json()["id"].clone()];
    expected.sort_by_key(Value::to_string);
    assert_eq!(left, expected);
}

#[tokio::test]
async fn a_deleted_project_has_no_bookings_to_come() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    api.book_for((&user, "p1"), 600.0, 300.0).await;
    api.book_for((&user, "p2"), 1200.0, 300.0).await;

    let path = "/projects/p1/bookings";
    let by_user = api.cloud("DELETE", path, &cloud_user(&user)).await;
    let by_admin = api.admin("DELETE", path).await;

    assert_eq!(by_user.status, 403);
    assert_eq!(by_admin.status, 200);
    let left = api.stored_bookings().await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].project_id.as_deref(), Some("p2"));
}

#[tokio::test]
async fn cancel_completed_booking() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let now = Utc::now();
    let id = api
        .insert_booking(
            &user,
            now - TimeDelta::hours(1),
            now - TimeDelta::minutes(1),
        )
        .await;

    let response = cancel(&api, &user, &id, false).await;

    let detail = format!("the booking of id {id} is already complete");
    assert_eq!(response.both(), (400, json!({"detail": detail})));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_overlapping_bookings_book_the_slot_once() {
    let api = Arc::new(TestApi::start().await);
    let start = Utc::now() + TimeDelta::minutes(5);

    let requests: Vec<_> = (0..8)
        .map(|_| {
            let api = Arc::clone(&api);
            tokio::spawn(async move {
                let end = start + TimeDelta::minutes(10);
                api.book_at(&uuid4(), start, end).await.status.as_u16()
            })
        })
        .collect();

    let mut statuses = Vec::new();
    for request in requests {
        statuses.push(request.await.unwrap());
    }
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 409, 409, 409, 409, 409, 409, 409]);
    assert_eq!(api.stored_bookings().await.len(), 1);
}

#[tokio::test]
async fn change_booking() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let start = midnight(1);
    let minutes = TimeDelta::minutes;
    // as many as the user may have on the day
    let booking = api.book_at(&user, start, start + minutes(10)).await.json();
    api.book_at(&user, start + minutes(30), start + minutes(40))
        .await;
    let id = booking["id"].as_str().unwrap();

    // over its own old time, up to the other
    let times = (start + minutes(5), start + minutes(30));
    let own = change(&api, (&user, false), id, times).await;
    let times = (start + minutes(50), start + minutes(55));
    let by_admin = change(&api, (&uuid4(), true), id, times).await;

    assert_eq!(own.status, 200, "{}", own.json());
    assert_eq!(own.json()["id"], id);
    assert_eq!(own.json()["total_duration"], json!(1500.0));
    assert_eq!(by_admin.status, 200, "{}", by_admin.json());
    assert_eq!(by_admin.json()["user_id"], user);
    let stored = api.stored_bookings().await;
    let stored = stored.iter().find(|booking| booking.id == id).unwrap();
    assert_eq!((stored.start_utc, stored.end_utc), times);
}

#[tokio::test]
async fn a_booking_that_may_not_be_changed_stays_as_it_is() {
    let api = TestApi::start().await;
    let (user, other) = (api.new_user().await, api.new_user().await);
    let (start, next_day) = (midnight(1), midnight(2));
    let minutes = TimeDelta::minutes;
    let booking = api.book_at(&user, start, start + minutes(10)).await.json();
    let id = booking["id"].as_str().unwrap();
    api.book_at(&other, start + minutes(20), start + minutes(30))
        .await;
    for hour in 0..2 {
        let start = next_day + TimeDelta::hours(hour);
        api.book_at(&user, start, start + minutes(10)).await;
    }
    let before = api.stored_bookings().await;
    let later = start + minutes(40);

    for (asker, from, length, status) in [
        (&user, start + minutes(15), 10, 409),
        (&user, next_day + TimeDelta::hours(5), 10, 400),
        (&user, later, 100, 422),
        (&user, later, -5, 422),
        (&user, start - TimeDelta::days(3), 10, 422),
        (&other, later, 10, 404),
    ] {
        let times = (from, from + minutes(length));
        let response = change(&api, (asker, false), id, times).await;

        assert_eq!(response.status, status, "{}", response.json());
        assert_eq!(api.stored_bookings().await, before);
    }
}

#[tokio::test]
async fn change_active_booking() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let now = Utc::now();
    let id = api
        .insert_booking(&user, now, now + TimeDelta::minutes(5))
        .await;

    let later = now + TimeDelta::hours(1);
    let times = (later, later + TimeDelta::minutes(5));
    let response = change(&api, (&user, false), &id, times).await;

    let detail = format!("the booking of id {id} is already active");
    assert_eq!(response.both(), (400, json!({"detail": detail})));
}

#[tokio::test]
async fn unauthenticated_change_booking() {
    let api = TestApi::start().await;
    let path = format!("/bookings/{}", uuid4());

    let response = api.anonymous("PUT", &path).await;

    let expected = json!({"detail": "user not authenticated"});
    assert_eq!(response.both(), (401, expected));
}
