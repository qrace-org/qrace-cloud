// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Bookings of a device and its upkeep, which its runner does for those who may ask.

use axum::http::{Method, StatusCode};
use futures_util::StreamExt;
use serde_json::{Value, json};

use crate::utils::browser::{Browser, SharedCloud, read_change, watch};
use crate::utils::cloud::Answer;
use crate::utils::runner::{Asked, Socket, describe_device};

const LOKE: &str = "/api/v1/devices/loke";
const ID: &str = "68530559-b54d-4ffe-9f3b-d17bbf141c43";

/// Starts a cloud that has a link to a device.
async fn start() -> (SharedCloud, Socket) {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let mut events = Socket::open(address, "ws", "loke").await.unwrap();
    events.tell("initialized", describe_device("loke")).await;
    let link = Socket::open(address, "links", "loke").await.unwrap();
    let ada = shared.sign_in("ada").await;
    while ada.get(LOKE).await.json()["is_online"] == false {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    (shared, link)
}

/// Asks the cloud for a change, with the runner's answer to what the cloud then asks of it.
async fn change(
    browser: &Browser<'_>,
    link: &mut Socket,
    (method, path, body): (Method, &str, Value),
    (status, answer): (u16, Value),
) -> (Answer, Asked) {
    let path = format!("{LOKE}{path}");
    let answer = answer.to_string();
    tokio::join!(browser.change(method, &path, &body), async {
        let asked = link.read_request().await;
        link.answer(&asked, status, answer.as_bytes()).await;
        asked
    })
}

/// Gets something of the device, with the runner's answer.
async fn get(
    browser: &Browser<'_>,
    link: &mut Socket,
    path: &str,
    answer: Value,
) -> (Answer, Asked) {
    let path = format!("{LOKE}{path}");
    let answer = answer.to_string();
    tokio::join!(browser.get(&path), async {
        let asked = link.read_request().await;
        link.answer(&asked, 200, answer.as_bytes()).await;
        asked
    })
}

fn write_booking(user_id: &str) -> Value {
    json!({
        "id": ID, "device_name": "loke", "user_id": user_id, "total_duration": 60.0,
        "start_utc": "2027-01-01T10:00:00Z", "end_utc": "2027-01-01T10:01:00Z",
    })
}

async fn get_id(browser: &Browser<'_>) -> String {
    let me = browser.get("/api/v1/me").await.json();
    me["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_user_books_a_device_for_themselves() {
    let (shared, mut link) = start().await;
    let ada = shared.sign_in("ada").await;
    let id = get_id(&ada).await;
    let times =
        json!({"starts_at": "2027-01-01T11:00:00+01:00", "ends_at": "2027-01-01T10:01:00Z"});

    let new = (Method::POST, "/bookings", times);
    let (made, asked) = change(&ada, &mut link, new, (200, write_booking(&id))).await;
    let old = (Method::DELETE, &*format!("/bookings/{ID}"), json!({}));
    let (cancelled, cancel) = change(&ada, &mut link, old, (200, json!({}))).await;

    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    assert_eq!(made.json()["starts_at"], "2027-01-01T10:00:00Z");
    assert_eq!(asked.what(), "POST /loke/bookings");
    assert_eq!(asked.json()["start_utc"], "2027-01-01T10:00:00.000Z");
    assert_eq!(asked.head["headers"]["x-qrace-user-id"], id);
    assert_eq!(cancelled.status, StatusCode::NO_CONTENT);
    let expected = format!("POST /loke/bookings/{ID}/cancel");
    assert_eq!(cancel.what(), expected);
}

/// Moves a booking of the user's, which the runner lists before it answers.
async fn move_own(
    browser: &Browser<'_>,
    link: &mut Socket,
    booking: &Value,
    times: &Value,
    (status, answer): (u16, Value),
) -> (Answer, Asked) {
    let path = format!("{LOKE}/bookings/{ID}");
    let page = json!({"skip": 0, "limit": 200, "data": [booking]}).to_string();
    let answer = answer.to_string();
    tokio::join!(browser.change(Method::PUT, &path, times), async {
        let asked = link.read_request().await;
        link.answer(&asked, 200, page.as_bytes()).await;
        let asked = link.read_request().await;
        link.answer(&asked, status, answer.as_bytes()).await;
        asked
    })
}

#[tokio::test]
async fn a_booking_for_a_project_is_moved_by_one_who_could_make_it() {
    let (shared, mut link) = start().await;
    let ada = shared.sign_in("ada").await;
    let bob = shared.sign_in("bob").await;
    let of_ada = ada.get("/api/v1/projects").await.json()["data"][0]["id"].clone();
    let of_bob = bob.get("/api/v1/projects").await.json()["data"][0]["id"].clone();
    let times = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z"});
    let mut booking = write_booking(&get_id(&ada).await);
    booking["project_id"] = of_ada;

    let (moved, _) = move_own(&ada, &mut link, &booking, &times, (200, booking.clone())).await;
    booking["project_id"] = of_bob;
    let page = json!({"skip": 0, "limit": 200, "data": [booking]});
    let path = format!("/bookings/{ID}");
    let (refused, _) = change(&ada, &mut link, (Method::PUT, &path, times), (200, page)).await;

    assert_eq!(moved.status, StatusCode::OK, "{}", moved.body);
    assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
}

#[tokio::test]
async fn a_user_moves_a_booking_by_the_rules_of_a_new_one() {
    let (shared, mut link) = start().await;
    let ada = shared.sign_in("ada").await;
    let root = shared.sign_in("root").await;
    let id = get_id(&ada).await;
    let path = format!("/bookings/{ID}");
    let times = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z"});
    let backwards = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T09:00:00Z"});
    let new = (Method::PUT, &*path, times.clone());
    let booking = write_booking(&id);

    let (moved, asked) = move_own(&ada, &mut link, &booking, &times, (200, booking.clone())).await;
    let full = (409, json!({"detail": "another booking is there"}));
    let (refused, _) = move_own(&ada, &mut link, &booking, &times, full).await;
    let full_path = format!("{LOKE}{path}");
    let backwards = ada.change(Method::PUT, &full_path, &backwards).await;
    shared.cloud.run_sql("UPDATE projects SET qpu_us = 0").await;
    let page = json!({"skip": 0, "limit": 200, "data": [booking]});
    let (without_time, _) = change(&ada, &mut link, new.clone(), (200, page)).await;
    let (by_admin, _) = move_own(&root, &mut link, &booking, &times, (200, booking.clone())).await;

    assert_eq!(moved.status, StatusCode::OK, "{}", moved.body);
    assert_eq!(moved.json()["id"], ID);
    assert_eq!(moved.json()["ends_at"], "2027-01-01T10:01:00Z");
    assert_eq!(asked.what(), format!("PUT /loke/bookings/{ID}"));
    assert_eq!(asked.json()["start_utc"], "2027-01-01T10:00:00.000Z");
    assert_eq!(asked.head["headers"]["x-qrace-user-id"], id);
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(refused.json()["detail"], "another booking is there");
    assert_eq!(backwards.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(without_time.status, StatusCode::FORBIDDEN);
    assert_eq!(by_admin.status, StatusCode::OK, "{}", by_admin.body);
}

#[tokio::test]
async fn a_user_does_not_move_the_booking_of_another() {
    let (shared, mut link) = start().await;
    let eve = shared.sign_in("eve").await;
    let id = get_id(&eve).await;
    let times = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z"});

    let new = (Method::PUT, &*format!("/bookings/{ID}"), times);
    let refusal = (404, json!({"detail": "the booking was not found"}));
    let (answer, asked) = change(&eve, &mut link, new, refusal).await;

    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_eq!(asked.head["headers"]["x-qrace-user-id"], id);
}

#[tokio::test]
async fn everyone_who_looks_hears_of_a_booking() {
    let (shared, mut link) = start().await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let address = shared.cloud.serve().await;
    let mut of_eve = watch(address, &eve.cookie).await.bytes_stream();
    let times = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z"});
    let new = (Method::POST, "/bookings", times);
    let old = (Method::DELETE, &*format!("/bookings/{ID}"), json!({}));

    let refusal = (409, json!({"detail": "another booking is there"}));
    change(&ada, &mut link, new.clone(), refusal).await;
    change(&ada, &mut link, new, (200, write_booking("ada"))).await;
    let times = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z"});
    let booking = write_booking("ada");
    move_own(&ada, &mut link, &booking, &times, (200, booking.clone())).await;
    change(&ada, &mut link, old, (200, json!({}))).await;

    for _ in 0..3 {
        let heard = read_change(&of_eve.next().await.unwrap().unwrap());
        assert_eq!(heard, json!({"kind": "booking", "device": "loke"}));
    }
    let more = tokio::time::timeout(std::time::Duration::from_millis(200), of_eve.next()).await;
    assert!(more.is_err(), "{more:?}");
}

#[tokio::test]
async fn nobody_books_a_device_far_ahead() {
    let (shared, _link) = start().await;
    let ada = shared.sign_in("ada").await;
    let day = chrono::Utc::now() + chrono::TimeDelta::days(31);
    let times = json!({"starts_at": day, "ends_at": day + chrono::TimeDelta::minutes(1)});

    let path = format!("{LOKE}/bookings");
    let answer = ada.change(Method::POST, &path, &times).await;

    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(answer.body.contains("within 30 days"), "{}", answer.body);
}

#[tokio::test]
async fn a_booking_that_the_device_refuses_is_refused_in_its_words() {
    let (shared, mut link) = start().await;
    let ada = shared.sign_in("ada").await;
    let times = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z"});

    let new = (Method::POST, "/bookings", times);
    let refusal = (409, json!({"detail": "another booking is there"}));
    let (answer, _) = change(&ada, &mut link, new, refusal).await;

    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_eq!(answer.json()["detail"], "another booking is there");
}

#[tokio::test]
async fn whose_a_booking_is_only_they_and_administrators_see() {
    let (shared, mut link) = start().await;
    let ada = shared.sign_in("ada").await;
    let bob = shared.sign_in("bob").await;
    let root = shared.sign_in("root").await;
    let id = get_id(&ada).await;
    let page = json!({"skip": 0, "limit": 50, "data": [write_booking(&id)]});
    let path = "/bookings?mine=true&since=2027-01-01T00:00:00Z";

    let mut seen = Vec::new();
    for browser in [&ada, &bob, &root] {
        let (answer, _) = get(browser, &mut link, "/bookings", page.clone()).await;
        seen.push(answer.json()["data"][0]["user_id"].clone());
    }
    let (_, asked) = get(&ada, &mut link, path, page.clone()).await;

    assert_eq!(seen, [json!(id), Value::Null, json!(id)]);
    assert_eq!(
        asked.what(),
        format!(
            "GET /loke/bookings?sort=start_utc&skip=0&limit=50&min_end_utc=2027-01-01T00%3A00%3A00.000Z&user_id={id}"
        )
    );
}

#[tokio::test]
async fn a_member_books_for_a_project_which_only_members_and_administrators_see() {
    let (shared, mut link) = start().await;
    let ada = shared.sign_in("ada").await;
    let bob = shared.sign_in("bob").await;
    let root = shared.sign_in("root").await;
    let id = get_id(&ada).await;
    let project = ada.get("/api/v1/projects").await.json()["data"][0]["id"].clone();
    let mut booking = write_booking(&id);
    booking["scope"] = json!("project");
    booking["project_id"] = project.clone();
    let page = json!({"skip": 0, "limit": 50, "data": [booking]});
    let for_project = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z",
        "scope": "project", "project_id": project});
    let new = (Method::POST, "/bookings", for_project.clone());

    let (made, asked) = change(&ada, &mut link, new, (200, booking.clone())).await;
    let path = format!("{LOKE}/bookings");
    let by_stranger = bob.change(Method::POST, &path, &for_project).await;
    let mut seen = Vec::new();
    for browser in [&ada, &bob, &root] {
        let (answer, _) = get(browser, &mut link, "/bookings", page.clone()).await;
        let shown = answer.json()["data"][0].clone();
        seen.push((shown["scope"].clone(), shown["project_id"].clone()));
    }

    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    assert_eq!(made.json()["project_id"], project);
    assert_eq!(asked.json()["scope"], "project");
    assert_eq!(asked.json()["project_id"], project);
    assert_eq!(by_stranger.status, StatusCode::NOT_FOUND);
    let scope = json!("project");
    let of_member = (scope.clone(), project);
    let of_stranger = (scope, Value::Null);
    assert_eq!(seen, [of_member.clone(), of_stranger, of_member]);
}

#[tokio::test]
async fn a_runner_that_knows_no_projects_is_too_old_to_be_booked_for_one() {
    let (shared, mut link) = start().await;
    let ada = shared.sign_in("ada").await;
    let project = ada.get("/api/v1/projects").await.json()["data"][0]["id"].clone();
    let booking = write_booking(&get_id(&ada).await);
    let new = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z",
        "scope": "project", "project_id": project});

    let path = format!("{LOKE}/bookings");
    for (status, is_said_to_stay) in [(200, false), (403, true)] {
        let (answer, cancelled) = tokio::join!(ada.change(Method::POST, &path, &new), async {
            let asked = link.read_request().await;
            let booking = booking.to_string();
            link.answer(&asked, 200, booking.as_bytes()).await;
            let asked = link.read_request().await;
            link.answer(&asked, status, b"{}").await;
            asked
        });

        assert_eq!(answer.status, StatusCode::BAD_GATEWAY, "{}", answer.body);
        let is_told = answer.body.contains("has booked it for you alone");
        assert_eq!(is_told, is_said_to_stay, "{}", answer.body);
        let expected = format!("POST /loke/bookings/{ID}/cancel");
        assert_eq!(cancelled.what(), expected);
    }
}

#[tokio::test]
async fn a_booking_names_a_project_if_it_is_for_one_and_only_then() {
    let (shared, _link) = start().await;
    let ada = shared.sign_in("ada").await;
    let project = ada.get("/api/v1/projects").await.json()["data"][0]["id"].clone();
    let path = format!("{LOKE}/bookings");
    for more in [
        json!({"scope": "project"}),
        json!({"scope": "individual", "project_id": project}),
        json!({"project_id": project}),
    ] {
        let mut new =
            json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z"});
        new.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());

        let answer = ada.change(Method::POST, &path, &new).await;

        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY, "{more}");
    }
}

#[tokio::test]
async fn one_who_may_run_nothing_books_nothing() {
    let (shared, _link) = start().await;
    let ada = shared.sign_in("ada").await;
    shared.cloud.run_sql("UPDATE projects SET qpu_us = 0").await;
    let times = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T10:01:00Z"});

    let path = format!("{LOKE}/bookings");
    let answer = ada.change(Method::POST, &path, &times).await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
}

#[tokio::test]
async fn an_administrator_switches_a_device_and_calibrates_it() {
    let (shared, mut link) = start().await;
    let root = shared.sign_in("root").await;
    let recipes = json!([{"name": "readout", "label": "Readout", "nodes": ["ro"], "trigger": "manual", "interval": null,
        "next_run_at": null}]);
    let run = json!({"id": ID, "recipe": null, "status": "started", "due_at": "2027-01-01T10:00:00Z",
        "started_at": null, "ended_at": null, "interval": 60.0, "error": null, "is_cancel_requested": false});

    for (method, path, body, expected) in [
        (
            Method::PUT,
            "/switch",
            json!({"is_on": false}),
            "POST /loke/switch/off",
        ),
        (
            Method::PUT,
            "/switch",
            json!({"is_on": true}),
            "POST /loke/switch/on",
        ),
        (
            Method::PUT,
            "/recalibration-schedule",
            json!({"starts_at": "2027-01-01T10:00:00Z", "interval": 60}),
            "POST /loke/recalibration/init?start_timestamp=2027-01-01T10%3A00%3A00.000Z&interval=60",
        ),
        (
            Method::PUT,
            "/recalibration-schedule",
            json!({"interval": 0}),
            "POST /loke/recalibration/init?interval=0",
        ),
        (
            Method::DELETE,
            "/recalibration-schedule",
            json!({}),
            "POST /loke/recalibration/cancel",
        ),
        (
            Method::POST,
            &format!("/recalibrations/{ID}/cancel"),
            json!({}),
            &format!("POST /loke/recalibration/runs/{ID}/cancel"),
        ),
    ] {
        let (answer, asked) =
            change(&root, &mut link, (method, path, body), (200, json!({}))).await;
        assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.body);
        assert_eq!(asked.what(), expected);
        assert_eq!(asked.head["headers"]["x-qrace-is-admin"], "True");
    }
    let (runs, _) = get(&root, &mut link, "/recalibrations", json!([run])).await;
    assert_eq!(runs.json()["data"][0]["status"], "started");
    let (listed, _) = get(&root, &mut link, "/recipes", recipes.clone()).await;
    assert_eq!(listed.json()[0]["label"], "Readout");

    // A name that the device does not have never becomes a part of a path that the cloud signs.
    let strange = (Method::POST, "/recipes/x%2Frun%3F/run", json!({}));
    let (refused, _) = change(&root, &mut link, strange, (200, recipes.clone())).await;
    assert_eq!(refused.status, StatusCode::NOT_FOUND);
    let path = format!("{LOKE}/recipes/readout/run");
    let nothing = json!({});
    let (ran, asked) = tokio::join!(root.change(Method::POST, &path, &nothing), async {
        let list = link.read_request().await;
        link.answer(&list, 200, recipes.to_string().as_bytes())
            .await;
        let asked = link.read_request().await;
        link.answer(&asked, 200, b"{}").await;
        asked
    });
    assert_eq!(ran.status, StatusCode::NO_CONTENT, "{}", ran.body);
    assert_eq!(asked.what(), "POST /loke/recalibration/recipes/readout/run");
}

#[tokio::test]
async fn an_administrator_follows_a_calibration_step_by_step() {
    let (shared, mut link) = start().await;
    let root = shared.sign_in("root").await;
    let nodes = json!([{
        "name": "t1", "status": "finished", "element": "qubit", "depends_on": [], "stores": ["t1_time"],
        "elements": ["q1", "q2"], "failed": ["q2"], "started_at": "2027-01-01T10:00:00Z", "ended_at": null,
    }]);
    let value =
        json!({"name": "time", "value": 5e-5, "error": 1e-6, "unit": "s", "stored_as": "t1_time"});
    let line = json!({"at": [], "measured": [1.0, 0.5], "fitted": null});
    let results = json!([
        {
            "element": "q1", "error": null, "values": [value],
            "sweep": {"name": "delays", "unit": "s", "points": [0.0, 5e-5], "lines": [line], "qubit": null},
            "shots": null,
        },
        {
            "element": "q2", "error": "no decay", "values": [], "sweep": null,
            "shots": {"states": [{"state": 0, "points": [[0.5, 1.0]]}], "boundaries": [[[0.0, 0.0], [1.0, 1.0]]]},
        },
    ]);
    let path = format!("/recalibrations/{ID}/nodes");

    let (listed, asked) = get(&root, &mut link, &path, nodes.clone()).await;
    let path = format!("{path}/0/results");
    let (found, asked_results) = get(&root, &mut link, &path, results.clone()).await;

    assert_eq!(listed.json(), nodes);
    let expected = format!("GET /loke/recalibration/runs/{ID}/nodes");
    assert_eq!(asked.what(), expected);
    assert_eq!(found.json(), results);
    assert_eq!(asked_results.what(), format!("{expected}/0/results"));
}

#[tokio::test]
async fn only_an_administrator_looks_after_a_device() {
    let (shared, _link) = start().await;
    let ada = shared.sign_in("ada").await;

    let path = format!("{LOKE}/switch");
    let switched = ada
        .change(Method::PUT, &path, &json!({"is_on": false}))
        .await;
    let recipes = ada.get(&format!("{LOKE}/recipes")).await;
    let nodes = ada.get(&format!("{LOKE}/recalibrations/{ID}/nodes")).await;

    assert_eq!(nodes.status, StatusCode::FORBIDDEN);
    assert_eq!(switched.status, StatusCode::FORBIDDEN);
    assert_eq!(recipes.status, StatusCode::FORBIDDEN);
}
