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

//! What people get of what is held about them, and how it is forgotten.

use std::time::Duration;

use axum::http::{Method, StatusCode};
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::utils::browser::{Browser, MAIL, SharedCloud, read_change, watch};
use crate::utils::runner::{Socket, describe_device};

const POST: Method = Method::POST;
const DELETE: Method = Method::DELETE;
const ME: &str = "/api/v1/me";

/// A cloud with a device that has told of itself, and the ends of its events and of its link.
async fn start(more: &str) -> (SharedCloud, Socket, Socket) {
    let shared = SharedCloud::start_with_devices(more, &["loke"]).await;
    let address = shared.cloud.serve().await;
    let mut events = Socket::open(address, "ws", "loke").await.unwrap();
    events.tell("initialized", describe_device("loke")).await;
    let link = Socket::open(address, "links", "loke").await.unwrap();
    (shared, events, link)
}

/// Has a user ask for a job in their own project, and gives its id.
async fn create_job(user: &Browser<'_>) -> String {
    user.wait_for_loke(true).await;
    let project = user.get("/api/v1/projects").await.json()["data"][0].clone();
    let new = json!({"device": "loke", "project_id": project["id"]});
    let answer = user.change(POST, "/api/v1/jobs", &new).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    answer.json()["job_id"].as_str().unwrap().to_owned()
}

async fn erase(user: &Browser<'_>, path: &str) -> StatusCode {
    user.change(DELETE, path, &json!({})).await.status
}

#[tokio::test]
async fn people_read_who_holds_what_about_them_and_for_how_long() {
    let settings = "retention.job_days = 7\nprivacy = { controller = \"The Lab\", log_days = 30, \
                    legal_basis.service = \"Contract\" }\n";
    let shared = SharedCloud::start_with(settings).await;

    let told = shared.cloud.get("/api/v1/privacy").await.json();

    assert_eq!(told["controller"], "The Lab");
    assert_eq!(told["contact"], Value::Null);
    assert_eq!(told["log_days"], 30);
    assert_eq!(told["legal_basis"], json!({"service": "Contract"}));
    let retention = json!({
        "warning_days": 30, "job_days": 7, "request_days": 365, "notice_days": 90, "audit_days": 365,
    });
    assert_eq!(told["retention"], retention);
}

#[tokio::test]
async fn people_read_the_longest_time_that_a_device_keeps_things_if_each_tells() {
    let shared = SharedCloud::start_with_devices("", &["loke", "thor"]).await;
    let address = shared.cloud.serve().await;
    let mut found = Vec::new();

    for (name, days) in [("loke", 14), ("thor", 30)] {
        let mut events = Socket::open(address, "ws", name).await.unwrap();
        for days in [None, Some(days)] {
            let mut device = describe_device(name);
            device["job_days"] = json!(days);
            device["past_booking_days"] = json!(days.map(|days| days * 10));
            events.tell("initialized", device).await;
            let told = shared.cloud.get("/api/v1/privacy").await.json();
            let told = &told["device_retention"];
            found.push((
                told["job_days"].as_i64(),
                told["past_booking_days"].as_i64(),
            ));
        }
    }

    let none = (None, None);
    // One that has told nothing yet may keep them for longer.
    let expected = [none, none, none, (Some(30), Some(300))];
    assert_eq!(found, expected);
}

#[tokio::test]
async fn a_user_gets_all_that_is_held_about_them_and_nothing_of_another() {
    let (shared, _events, link) = start("").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let job = create_job(&ada).await;
    create_job(&eve).await;
    ada.create_token(None).await;
    link.close().await;

    let data = ada.get(&format!("{ME}/data")).await.json();

    assert_eq!(data["user"]["email"], "ada@example.com");
    assert_eq!(data["logins"][0]["provider"], "university");
    assert_eq!(data["logins"][0]["email"], "ada@example.com");
    assert_eq!(data["sessions_end_at"].as_array().unwrap().len(), 1);
    assert_eq!(data["projects"].as_array().unwrap().len(), 1);
    assert_eq!(data["tokens"][0]["title"], "laptop");
    let jobs = data["jobs"].as_array().unwrap();
    assert_eq!((jobs.len(), &jobs[0]["job_id"]), (1, &json!(job)));
    assert!(!data.to_string().contains("eve@"), "{data}");
}

#[tokio::test]
async fn a_user_gets_where_the_circuits_of_a_job_are_and_a_result_that_no_file_has() {
    let (shared, _events, link) = start("").await;
    let ada = shared.sign_in("ada").await;
    let id = create_job(&ada).await;
    link.close().await;
    let get_job = async || ada.get(&format!("{ME}/data")).await.json()["jobs"][0].clone();

    let waiting = get_job().await;
    let end = r#"UPDATE jobs SET delivery = 'delivered', data = 'missing', result = '{"memory":[["0x1"]]}'"#;
    shared.cloud.run_sql(end).await;
    let ended = get_job().await;

    let address = format!("http://127.0.0.1:8012/api/v1/jobs/{id}/circuits");
    assert_eq!(waiting["circuits_url"], Value::Null);
    assert_eq!(ended["circuits_url"], address);
    assert_eq!(ended["download_url"], Value::Null);
    assert_eq!(ended["result"]["memory"], json!([["0x1"]]));
}

#[tokio::test]
async fn a_user_gets_all_their_bookings_and_the_names_of_devices_that_do_not_tell_them() {
    let (shared, _events, mut link) = start("").await;
    shared.cloud.add_device("thor").await;
    let address = shared.cloud.serve().await;
    let mut of_thor = Socket::open(address, "ws", "thor").await.unwrap();
    of_thor.tell("initialized", describe_device("thor")).await;
    let ada = shared.sign_in("ada").await;
    let id = ada.get(ME).await.json()["id"].as_str().unwrap().to_owned();
    let booking = json!({
        "id": "1", "user_id": id, "start_utc": "2020-01-01T00:00:00Z", "end_utc": "2020-01-01T01:00:00Z",
    });

    let path = format!("{ME}/data");
    let (data, asked) = tokio::join!(ada.get(&path), async {
        let mut asked = Vec::new();
        for count in [200, 1] {
            let request = link.read_request().await;
            let page = json!({"data": vec![&booking; count]}).to_string();
            link.answer(&request, 200, page.as_bytes()).await;
            asked.push(request.what());
        }
        asked
    });

    let data = data.json();
    assert_eq!(data["missing_devices"], json!(["thor"]));
    assert_eq!(data["bookings"].as_array().unwrap().len(), 1);
    assert_eq!(data["bookings"][0]["device"], "loke");
    let bookings = data["bookings"][0]["bookings"].as_array().unwrap();
    assert_eq!(bookings.len(), 201);
    assert_eq!(bookings[0]["ends_at"], "2020-01-01T01:00:00Z");
    for (asked, skip) in asked.iter().zip([0, 200]) {
        let query = format!("sort=start_utc&skip={skip}&limit=200&user_id={id}");
        assert_eq!(asked, &format!("GET /loke/bookings?{query}"));
    }
}

#[tokio::test]
async fn a_user_who_deletes_themselves_is_forgotten_here_and_at_the_device() {
    let (shared, _events, mut link) = start("").await;
    let ada = shared.sign_in("ada").await;
    let id = ada.get(ME).await.json()["id"].as_str().unwrap().to_owned();
    let job = create_job(&ada).await;
    let token = ada.create_token(None).await;

    let by_token = shared
        .cloud
        .send_with(&token, DELETE, ME, &json!({}))
        .await
        .status;
    let deleted = erase(&ada, ME).await;
    let asked = link.read_request().await;
    // It could not, so it is asked again.
    link.answer(&asked, 500, b"{}").await;
    let (_, again) = tokio::join!(shared.cloud.cloud.clean_up(), async {
        let asked = link.read_request().await;
        link.answer(&asked, 404, b"{}").await;
        asked
    });
    shared.cloud.cloud.clean_up().await;

    assert_eq!(by_token, StatusCode::FORBIDDEN);
    assert_eq!(deleted, StatusCode::NO_CONTENT);
    assert_eq!(asked.what(), format!("DELETE /loke/users/{id}"));
    assert_eq!(again.what(), asked.what());
    assert_eq!(ada.get(ME).await.status, StatusCode::UNAUTHORIZED);
    let root = shared.sign_in("root").await;
    let job = root.get(&format!("/api/v1/jobs/{job}")).await;
    assert_eq!(job.status, StatusCode::NOT_FOUND);
    let users = root.get("/api/v1/users").await.body;
    assert!(!users.contains("ada@example.com"), "{users}");
    // Whoever comes back is somebody new.
    let back = shared.sign_in("ada").await;
    assert_ne!(back.get(ME).await.json()["id"], id);
}

#[tokio::test]
async fn everyone_who_looks_hears_that_the_bookings_of_a_deleted_user_went() {
    let (shared, _events, mut link) = start("").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let address = shared.cloud.serve().await;
    let mut of_eve = watch(address, &eve.cookie).await.bytes_stream();

    assert_eq!(erase(&ada, ME).await, StatusCode::NO_CONTENT);
    let asked = link.read_request().await;
    link.answer(&asked, 200, b"{}").await;

    let heard = read_change(&of_eve.next().await.unwrap().unwrap());
    assert_eq!(heard, json!({"kind": "booking", "device": "loke"}));
}

#[tokio::test]
async fn a_user_whom_a_device_cannot_forget_holds_up_no_other() {
    let (shared, _events, mut link) = start("").await;
    let mut paths = Vec::new();
    for name in ["ada", "eve"] {
        let user = shared.sign_in(name).await;
        let id = user.get(ME).await.json()["id"].as_str().unwrap().to_owned();
        assert_eq!(erase(&user, ME).await, StatusCode::NO_CONTENT);
        paths.push(format!("DELETE /loke/users/{id}"));
    }

    // Ada is asked for again in each round, and there may be one more as the link opens.
    let until_eve = async {
        loop {
            let asked = link.read_request().await;
            if asked.what() == paths[1] {
                break;
            }
            assert_eq!(asked.what(), paths[0]);
            link.answer(&asked, 500, b"{}").await;
        }
    };
    timeout(Duration::from_secs(5), until_eve).await.unwrap();
}

#[tokio::test]
async fn a_device_is_not_asked_to_forget_the_same_user_twice_at_once() {
    let (shared, _events, mut link) = start("").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    erase(&ada, ME).await;
    let of_ada = link.read_request().await;

    erase(&eve, ME).await;
    let meanwhile = timeout(Duration::from_millis(200), link.read_request()).await;
    link.answer(&of_ada, 200, b"{}").await;
    let of_eve = link.read_request().await;

    assert!(meanwhile.is_err());
    assert_ne!(of_eve.what(), of_ada.what());
}

#[tokio::test]
async fn nobody_leaves_a_project_or_the_cloud_without_an_owner() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let id = ada.get(ME).await.json()["id"].as_str().unwrap().to_owned();
    let user = format!("/api/v1/users/{id}");
    let new = json!({"name": "Notes", "owner_email": "ada@example.com"});
    let project = root.change(POST, "/api/v1/projects", &new).await.json();

    let owner = ada.change(DELETE, ME, &json!({})).await;

    assert_eq!(owner.status, StatusCode::CONFLICT);
    assert!(owner.body.contains("Notes"), "{}", owner.body);
    assert_eq!(ada.get(ME).await.status, StatusCode::OK);
    assert_eq!(erase(&root, ME).await, StatusCode::CONFLICT);
    assert_eq!(erase(&ada, &user).await, StatusCode::FORBIDDEN);
    let project = format!("/api/v1/projects/{}", project["id"].as_str().unwrap());
    assert_eq!(erase(&ada, &project).await, StatusCode::NO_CONTENT);
    assert_eq!(erase(&root, &user).await, StatusCode::NO_CONTENT);
    assert_eq!(erase(&root, &user).await, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn nobody_gets_a_project_while_they_are_forgotten() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let id = ada.get(ME).await.json()["id"].as_str().unwrap().to_owned();
    let wish = json!({"kind": "new-project", "name": "Pulses", "qpu_seconds": 1.0});
    let new = json!({"wish": wish, "reason": "It is for my thesis."});
    let request = ada.change(POST, "/api/v1/requests", &new).await.json();
    let new = json!({"name": "Notes", "owner_email": "root@example.com"});
    let project = root.change(POST, "/api/v1/projects", &new).await.json();
    // As if the cloud had stopped after the first step.
    let cloud = &shared.cloud;
    cloud.run_sql("INSERT INTO erasures (user_id, requested_at) SELECT id, 1 FROM users WHERE email = 'ada@example.com'").await;

    let decision = format!(
        "/api/v1/requests/{}/decision",
        request["id"].as_str().unwrap()
    );
    let granted = root
        .change(POST, &decision, &json!({"is_granted": true}))
        .await;
    let project = format!("/api/v1/projects/{}", project["id"].as_str().unwrap());
    let given = root
        .change(Method::PATCH, &project, &json!({"owner_id": id}))
        .await;
    cloud.cloud.clean_up().await;

    assert_eq!(granted.status, StatusCode::CONFLICT, "{}", granted.body);
    assert_eq!(given.status, StatusCode::CONFLICT, "{}", given.body);
    let users = root.get("/api/v1/users?email=ada").await.json();
    assert_eq!(users["data"], json!([]));
}

#[tokio::test]
async fn an_unused_account_is_forgotten_once_its_user_was_told() {
    let shared =
        SharedCloud::start_with(&format!("retention.unused_account_days = 100\n{MAIL}")).await;
    let ada = shared.sign_in("ada").await;
    let root = shared.sign_in("root").await;
    let cloud = &shared.cloud;
    let count_users = async || {
        let users = root.get("/api/v1/users?email=ada").await.json();
        users["data"].as_array().unwrap().len()
    };
    let list_notices = async || ada.get("/api/v1/notices").await.json()["data"].clone();
    // Long ago, for both, but an administrator stays.
    let leave = "UPDATE users SET last_active_at = 0";
    let pass_date = "UPDATE notices SET starts_at = 1, ends_at = 2 WHERE ends_at > 2";
    cloud.run_sql(leave).await;

    cloud.cloud.clean_up().await;
    cloud.cloud.clean_up().await;
    let told = list_notices().await;
    cloud.run_sql(leave).await;
    cloud.run_sql("UPDATE notices SET mail = 'failed'").await;
    cloud.run_sql(pass_date).await;
    cloud.cloud.clean_up().await;
    let told_again = list_notices().await;
    let count_untold = count_users().await;
    cloud.run_sql("UPDATE notices SET mail = 'sent'").await;
    cloud.run_sql(leave).await;
    cloud.cloud.clean_up().await;
    let count_early = count_users().await;
    cloud.run_sql(pass_date).await;
    cloud.cloud.clean_up().await;

    for told in [told, told_again] {
        let told = told.as_array().unwrap();
        assert_eq!(told.len(), 1, "{told:?}");
        let title = told[0]["title"].as_str().unwrap();
        assert!(title.starts_with("Your account will be deleted on"));
    }
    assert_eq!((count_untold, count_early, count_users().await), (1, 1, 0));
}

#[tokio::test]
async fn what_is_too_old_goes_and_the_rest_stays() {
    let (shared, mut events, _link) = start("retention.job_days = 7\n").await;
    let ada = shared.sign_in("ada").await;
    let ended = create_job(&ada).await;
    let open = create_job(&ada).await;
    let update = json!({"job_id": ended, "device": "loke", "status": "failed"});
    events.tell("job_updated", update).await;
    let cloud = &shared.cloud;
    let get = async |id: &str| ada.get(&format!("/api/v1/jobs/{id}")).await.status;

    cloud.cloud.clean_up().await;
    let young = get(&ended).await;
    cloud.run_sql("UPDATE jobs SET updated_at = 0").await;
    cloud.cloud.clean_up().await;

    assert_eq!(young, StatusCode::OK);
    assert_eq!(get(&ended).await, StatusCode::NOT_FOUND);
    assert_eq!(get(&open).await, StatusCode::OK);
}

#[tokio::test]
async fn a_job_that_cannot_be_forgotten_holds_up_no_other() {
    let (shared, mut events, _link) = start("retention.job_days = 7\n").await;
    let ada = shared.sign_in("ada").await;
    let stuck = create_job(&ada).await;
    let other = create_job(&ada).await;
    for (id, status) in [(&stuck, "failed"), (&other, "cancelled")] {
        let update = json!({"job_id": id, "device": "loke", "status": status});
        events.tell("job_updated", update).await;
    }
    let cloud = &shared.cloud;
    // A folder is not removed as a file is.
    cloud.write(&format!("jobs/circuits/{stuck}.json/file"), "");
    // Long ago, the one that is stuck before the other.
    cloud
        .run_sql("UPDATE jobs SET updated_at = CASE WHEN status = 'failed' THEN 0 ELSE 1 END")
        .await;
    let get = async |id: &str| ada.get(&format!("/api/v1/jobs/{id}")).await.status;

    cloud.cloud.clean_up().await;

    assert_eq!(get(&stuck).await, StatusCode::OK);
    assert_eq!(get(&other).await, StatusCode::NOT_FOUND);
}
