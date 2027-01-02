// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Leave to calibrate a device, and the bookings that it is for.

use std::net::SocketAddr;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::utils::browser::{Browser, SharedCloud};
use crate::utils::cloud::Answer;
use crate::utils::runner::{Asked, Socket, describe_device};

const ID: &str = "0d8a4c6e-7c0b-4a51-8a0c-2f1d3b5c7e90";
const REQUESTS: &str = "/api/v1/requests";
const BOOKINGS: &str = "/api/v1/devices/loke/bookings";

/// A cloud with two devices, and the link of the first, loke.
async fn start() -> (SharedCloud, Socket) {
    let shared = SharedCloud::start_with_devices("", &["loke", "thor"]).await;
    let address = shared.cloud.serve().await;
    let link = Socket::open(address, "links", "loke").await.unwrap();
    (shared, link)
}

/// Asks for a change, with the answers of the runner to what the cloud then asks of it.
async fn change(
    browser: &Browser<'_>,
    link: &mut Socket,
    (method, path, body): (Method, &str, Value),
    answers: &[(u16, Value)],
) -> (Answer, Vec<Asked>) {
    tokio::join!(browser.change(method, path, &body), async {
        let mut all = Vec::new();
        for (status, answer) in answers {
            let asked = link.read_request().await;
            let answer = answer.to_string();
            link.answer(&asked, *status, answer.as_bytes()).await;
            all.push(asked);
        }
        all
    })
}

async fn get_id(browser: &Browser<'_>) -> String {
    let me = browser.get("/api/v1/me").await.json();
    me["id"].as_str().unwrap().to_owned()
}

/// Lets a user calibrate loke, as an administrator, or no longer. Gives the status.
async fn set_leave(root: &Browser<'_>, user_id: &str, method: Method) -> StatusCode {
    let path = format!("/api/v1/users/{user_id}/calibration/loke");
    root.change(method, &path, &json!({})).await.status
}

fn write_booking(user_id: &str, status: &str) -> Value {
    json!({
        "id": ID, "user_id": user_id, "task_types": ["calibration"], "status": status,
        "start_utc": "2027-01-01T10:00:00Z", "end_utc": "2027-01-01T11:00:00Z",
    })
}

fn write_new() -> Value {
    json!({
        "starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T11:00:00Z",
        "task_types": ["calibration"], "reason": "Drag pulses.",
    })
}

/// Books loke for calibration, as a user who may, and gives the request for the approval.
async fn book(ada: &Browser<'_>, link: &mut Socket) -> Value {
    let booking = write_booking(&get_id(ada).await, "pending");
    let new = (Method::POST, BOOKINGS, write_new());
    let (made, _) = change(ada, link, new, &[(200, booking)]).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    list(ada, REQUESTS).await[0].clone()
}

async fn list(browser: &Browser<'_>, path: &str) -> Vec<Value> {
    let page = browser.get(path).await.json();
    page["data"].as_array().unwrap().clone()
}

/// The titles of all that someone is told, the newest first.
async fn list_titles(browser: &Browser<'_>) -> Vec<Value> {
    let notices = list(browser, "/api/v1/notices").await.into_iter();
    notices.map(|notice| notice["title"].clone()).collect()
}

fn get_path(request: &Value) -> String {
    format!("{REQUESTS}/{}", request["id"].as_str().unwrap())
}

#[tokio::test]
async fn leave_that_is_asked_for_is_of_one_device() {
    let (shared, _link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    let wish = json!({"wish": {"kind": "calibration", "device": "loke"}, "reason": "A thesis."});
    let request = ada.change(Method::POST, REQUESTS, &wish).await;
    let told = list_titles(&root).await;
    let decision = json!({"is_granted": true});
    let path = format!("{}/decision", get_path(&request.json()));
    let by_ada = ada.change(Method::POST, &path, &decision).await;
    let by_root = root.change(Method::POST, &path, &decision).await;
    let again = ada.change(Method::POST, REQUESTS, &wish).await;

    let elsewhere = ada
        .change(Method::POST, "/api/v1/devices/thor/bookings", &write_new())
        .await;

    assert_eq!(request.status, StatusCode::CREATED, "{}", request.body);
    assert_eq!(told, ["Calibration access request for loke"]);
    assert_eq!(by_ada.status, StatusCode::FORBIDDEN);
    assert_eq!(by_root.status, StatusCode::OK, "{}", by_root.body);
    assert_eq!(again.status, StatusCode::CONFLICT);
    let me = ada.get("/api/v1/me").await.json();
    assert_eq!(me["may_calibrate"], json!(["loke"]));
    let users = list(&root, "/api/v1/users?email=ada").await;
    assert_eq!(users[0]["may_calibrate"], json!(["loke"]));
    assert_eq!(elsewhere.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn only_an_administrator_gives_leave_and_takes_it_back() {
    let (shared, _link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    let id = get_id(&ada).await;
    let unknown = format!("/api/v1/users/{id}/calibration/odin");

    for method in [Method::PUT, Method::DELETE] {
        assert_eq!(
            set_leave(&ada, &id, method.clone()).await,
            StatusCode::FORBIDDEN
        );
        let none = root.change(method, &unknown, &json!({})).await;
        assert_eq!(none.status, StatusCode::NOT_FOUND);
    }
    let missing = set_leave(&root, &id, Method::DELETE).await;
    let given = set_leave(&root, &id, Method::PUT).await;
    let given_twice = set_leave(&root, &id, Method::PUT).await;
    let taken = set_leave(&root, &id, Method::DELETE).await;

    assert_eq!(missing, StatusCode::NOT_FOUND);
    assert_eq!([given, given_twice, taken], [StatusCode::NO_CONTENT; 3]);
    let titles = [
        "You may no longer book loke for calibration",
        "You may book loke for calibration",
    ];
    assert_eq!(list_titles(&ada).await, titles);
}

#[tokio::test]
async fn a_request_and_its_notices_tell_of_a_digital_twin() {
    let (shared, _link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    let id = get_id(&ada).await;
    let address = shared.cloud.serve().await;
    let mut events = Socket::open(address, "ws", "loke").await.unwrap();
    let mut twin = describe_device("loke");
    twin["twin_of"] = json!("thor");
    events.tell("initialized", twin).await;
    let wish = json!({"wish": {"kind": "calibration", "device": "loke"}, "reason": "A thesis."});
    let request = ada.change(Method::POST, REQUESTS, &wish).await.json();
    set_leave(&root, &id, Method::PUT).await;

    events.tell("initialized", describe_device("loke")).await;
    let wish = json!({"wish": {"kind": "calibration", "device": "thor"}, "reason": "A thesis."});
    let of_chip = ada.change(Method::POST, REQUESTS, &wish).await.json();
    let seen = ada.get(&get_path(&request)).await.json();

    assert_eq!(seen["twin_of"], "thor");
    assert!(of_chip.get("twin_of").is_none());
    assert_eq!(
        list_titles(&root).await,
        [
            "Calibration access request for thor",
            "Calibration access request for loke (digital twin)"
        ]
    );
    assert_eq!(
        list_titles(&ada).await,
        ["You may book loke (digital twin) for calibration"]
    );
}

#[tokio::test]
async fn a_booking_for_calibration_is_approved_at_its_device() {
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    let id = get_id(&ada).await;
    set_leave(&root, &id, Method::PUT).await;

    let new = (Method::POST, BOOKINGS, write_new());
    let answers = [(200, write_booking(&id, "pending"))];
    let (made, asked) = change(&ada, &mut link, new, &answers).await;
    let told = list(&root, "/api/v1/notices").await;
    let request = list(&root, &format!("{REQUESTS}?to_decide=true")).await[0].clone();
    let path = format!("{}/decision", get_path(&request));
    let grant = (Method::POST, &*path, json!({"is_granted": true}));
    let gone = [(404, json!({"detail": "no booking at these times"}))];
    let (too_late, _) = change(&root, &mut link, grant.clone(), &gone).await;
    let (granted, ordered) = change(&root, &mut link, grant, &[(200, json!({}))]).await;

    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    assert_eq!(made.json()["status"], "pending");
    assert_eq!(made.json()["task_types"], json!(["calibration"]));
    assert_eq!(asked[0].json()["task_types"], json!(["calibration"]));
    assert_eq!(asked[0].head["headers"]["x-qrace-is-calibrator"], "True");
    assert_eq!(told[0]["title"], "Booking request for loke");
    assert_eq!(
        told[0]["body"],
        "User: ada@example.com\nStart: 1 January 2027, 10:00 UTC\nEnd: 1 January 2027, 11:00 UTC\n\nDrag pulses."
    );
    assert_eq!(
        request["wish"],
        json!({
            "kind": "booking", "device": "loke", "booking_id": ID,
            "starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T11:00:00Z",
        })
    );
    assert_eq!(too_late.status, StatusCode::CONFLICT);
    assert_eq!(granted.status, StatusCode::OK, "{}", granted.body);
    let expected = format!("POST /loke/bookings/{ID}/approve");
    assert_eq!(ordered[0].what(), expected);
    let seen =
        json!({"start_utc": "2027-01-01T10:00:00.000Z", "end_utc": "2027-01-01T11:00:00.000Z"});
    assert_eq!(ordered[0].json(), seen);
    assert_eq!(ordered[0].head["headers"]["x-qrace-is-admin"], "True");
    assert_eq!(
        list_titles(&ada).await[0],
        "Booking request for loke approved"
    );
}

#[tokio::test]
async fn a_booking_stays_undecided_while_its_device_is_offline() {
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    set_leave(&root, &get_id(&ada).await, Method::PUT).await;
    let request = book(&ada, &mut link).await;
    link.close().await;
    root.wait_for_loke(false).await;

    let path = format!("{}/decision", get_path(&request));
    let decision = json!({"is_granted": false});
    let declined = root.change(Method::POST, &path, &decision).await;

    assert_eq!(declined.status, StatusCode::SERVICE_UNAVAILABLE);
    let request = ada.get(&get_path(&request)).await.json();
    assert_eq!(request["status"], "pending");
}

#[tokio::test]
async fn a_booking_that_is_declined_goes_from_its_device() {
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    set_leave(&root, &get_id(&ada).await, Method::PUT).await;
    let request = book(&ada, &mut link).await;

    let path = format!("{}/decision", get_path(&request));
    let decline = (Method::POST, &*path, json!({"is_granted": false}));
    let (declined, asked) = change(&root, &mut link, decline, &[(200, json!({}))]).await;

    assert_eq!(declined.json()["status"], "declined");
    let expected = format!("POST /loke/bookings/{ID}/decline");
    assert_eq!(asked[0].what(), expected);
}

#[tokio::test]
async fn a_booking_that_is_moved_is_to_be_approved_again() {
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    let id = get_id(&ada).await;
    set_leave(&root, &id, Method::PUT).await;
    let first = book(&ada, &mut link).await;
    let booking = write_booking(&id, "pending");

    let path = format!("{BOOKINGS}/{ID}");
    let times = json!({"starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T11:00:00Z"});
    let page = json!({"data": [booking.clone()]});
    let answers = [(200, page), (200, booking)];
    let (moved, asked) = change(&ada, &mut link, (Method::PUT, &path, times), &answers).await;

    assert_eq!(moved.status, StatusCode::OK, "{}", moved.body);
    assert_eq!(asked[1].head["headers"]["x-qrace-is-calibrator"], "True");
    let waiting = list(&root, &format!("{REQUESTS}?to_decide=true&status=pending")).await;
    assert_eq!(waiting.len(), 1);
    assert_ne!(waiting[0]["id"], first["id"]);
    assert_eq!(waiting[0]["reason"], "Drag pulses.");
    assert_eq!(list_titles(&root).await, ["Booking request for loke"]);
}

#[tokio::test]
async fn a_request_and_its_booking_end_together() {
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    let id = get_id(&ada).await;
    set_leave(&root, &id, Method::PUT).await;
    let cancel = format!("POST /loke/bookings/{ID}/cancel");

    let withdrawn = get_path(&book(&ada, &mut link).await);
    let withdraw = (Method::DELETE, &*withdrawn, json!({}));
    let (answer, asked) = change(&ada, &mut link, withdraw, &[(200, json!({}))]).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.body);
    assert_eq!(asked[0].what(), cancel);

    let cancelled = get_path(&book(&ada, &mut link).await);
    let page = json!({"data": [write_booking(&id, "pending")]});
    let path = format!("{BOOKINGS}/{ID}");
    let by_root = (Method::DELETE, &*path, json!({}));
    let answers = [(200, page), (200, json!({}))];
    let (answer, asked) = change(&root, &mut link, by_root, &answers).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.body);
    assert_eq!(asked[1].what(), cancel);

    for path in [withdrawn, cancelled] {
        assert_eq!(ada.get(&path).await.json()["status"], "withdrawn");
    }
    assert!(list_titles(&root).await.is_empty());
    assert_eq!(list_titles(&ada).await[0], "Booking of loke cancelled");
}

#[tokio::test]
async fn a_booking_that_nobody_decided_on_is_declined_once_it_starts() {
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    set_leave(&root, &get_id(&ada).await, Method::PUT).await;
    let started = get_path(&book(&ada, &mut link).await);
    shared
        .cloud
        .run_sql("UPDATE requests SET booking_id = 'started'")
        .await;
    let waiting = get_path(&book(&ada, &mut link).await);
    let later = "UPDATE requests SET starts_at = 4102444800000 WHERE booking_id <> 'started'";
    shared.cloud.run_sql(later).await;

    shared.cloud.cloud.tell_what_changed().await;

    let started = ada.get(&started).await.json();
    assert_eq!(started["status"], "declined");
    assert_eq!(started["answer"], "Nobody approved it before it started.");
    assert_eq!(ada.get(&waiting).await.json()["status"], "pending");
    assert_eq!(
        list_titles(&ada).await[0],
        "Booking request for loke rejected"
    );
}

#[tokio::test]
async fn a_device_cancels_what_has_lost_its_leave_or_its_project_once_it_is_online() {
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    let id = get_id(&ada).await;
    set_leave(&root, &id, Method::PUT).await;
    let request = get_path(&book(&ada, &mut link).await);
    link.close().await;
    root.wait_for_loke(false).await;

    set_leave(&root, &id, Method::DELETE).await;
    let new = json!({"name": "Notes", "owner_email": "ada@example.com", "qpu_seconds": 1.0});
    let project = root.change(Method::POST, "/api/v1/projects", &new).await;
    assert_eq!(project.status, StatusCode::CREATED, "{}", project.body);
    let project = project.json()["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/projects/{project}");
    let deleted = ada.change(Method::DELETE, &path, &json!({})).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.body);

    // What they were told to be cancelled is, also if they get leave again.
    set_leave(&root, &id, Method::PUT).await;

    let expected = [
        format!("DELETE /loke/users/{id}/calibration"),
        format!("DELETE /loke/projects/{project}/bookings"),
    ];
    let address = shared.cloud.serve().await;
    // A runner that is too old does not know how, and is asked again once it is a newer one.
    let link = open_for_cancelling(address, &expected, 404).await;
    link.close().await;
    root.wait_for_loke(false).await;
    let mut link = open_for_cancelling(address, &expected, 200).await;
    shared.cloud.cloud.clean_up().await;

    assert!(link.read_waiting_request().await.is_none());
    assert_eq!(ada.get(&request).await.json()["status"], "withdrawn");
}

/// Opens the link of `loke`, and answers what it is asked at once, which has to be `expected`, with a status.
async fn open_for_cancelling(address: SocketAddr, expected: &[String], status: u16) -> Socket {
    let mut link = Socket::open(address, "links", "loke").await.unwrap();
    for what in expected {
        let asked = link.read_request().await;
        assert_eq!(asked.what(), *what);
        link.answer(&asked, status, b"{}").await;
    }
    link
}

#[tokio::test]
async fn a_booking_gets_its_request_also_if_its_user_has_gone_meanwhile() {
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    let id = get_id(&ada).await;
    set_leave(&root, &id, Method::PUT).await;

    let new = write_new();
    let asked = tokio::select! {
        _ = ada.change(Method::POST, BOOKINGS, &new) => unreachable!("nobody has answered"),
        asked = link.read_request() => asked,
    };
    let booking = write_booking(&id, "pending").to_string();
    link.answer(&asked, 200, booking.as_bytes()).await;

    let mut requests = Vec::new();
    for _ in 0..200 {
        requests = list(&ada, REQUESTS).await;
        if !requests.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(requests[0]["wish"]["booking_id"], ID);
}

#[tokio::test]
async fn a_request_whose_booking_is_gone_is_declined_and_one_of_a_user_without_leave_not_approved()
{
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    set_leave(&root, &get_id(&ada).await, Method::PUT).await;
    let path = format!("{}/decision", get_path(&book(&ada, &mut link).await));
    // As if it was taken back while they booked.
    shared.cloud.run_sql("DELETE FROM calibrators").await;

    let grant = json!({"is_granted": true});
    let refused = root.change(Method::POST, &path, &grant).await;
    let decline = (Method::POST, &*path, json!({"is_granted": false}));
    let gone = [(404, json!({"detail": "no such booking"}))];
    let (declined, _) = change(&root, &mut link, decline, &gone).await;

    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
    assert_eq!(declined.status, StatusCode::OK, "{}", declined.body);
    assert_eq!(declined.json()["status"], "declined");
}

#[tokio::test]
async fn a_runner_that_lets_nobody_calibrate_says_so() {
    let (shared, mut link) = start().await;
    let (root, ada) = (shared.sign_in("root").await, shared.sign_in("ada").await);
    set_leave(&root, &get_id(&ada).await, Method::PUT).await;
    let refusal = json!({"detail": "no"});
    let too_old = "the runner of loke is too old to book it for calibration";
    let laboratory = "the laboratory of loke does not let users calibrate it";

    for (status, reason) in [(401, too_old), (403, laboratory)] {
        let new = (Method::POST, BOOKINGS, write_new());
        let (refused, _) = change(&ada, &mut link, new, &[(status, refusal.clone())]).await;

        assert_eq!(refused.json()["detail"], reason);
    }
    assert!(list(&ada, REQUESTS).await.is_empty());
}

#[tokio::test]
async fn a_booking_is_for_something_and_nobody_asks_to_approve_one_that_they_have_not_made() {
    let (shared, _link) = start().await;
    let ada = shared.sign_in("ada").await;
    for task_types in [json!([]), json!(["ordinary", "ordinary"]), json!(["other"])] {
        let mut new = write_new();
        new["task_types"] = task_types;
        let refused = ada.change(Method::POST, BOOKINGS, &new).await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let wish = json!({
        "kind": "booking", "device": "loke", "booking_id": ID,
        "starts_at": "2027-01-01T10:00:00Z", "ends_at": "2027-01-01T11:00:00Z",
    });

    let new = json!({"wish": wish, "reason": "Please."});
    let refused = ada.change(Method::POST, REQUESTS, &new).await;

    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
}
