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

//! Requests, and what everyone is told of them.

use std::time::Duration;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::utils::browser::{Browser, SharedCloud};
use crate::utils::cloud::Answer;

const POST: Method = Method::POST;
const PUT: Method = Method::PUT;
const DELETE: Method = Method::DELETE;

async fn ask_for(browser: &Browser<'_>, wish: Value) -> Value {
    let new = json!({"wish": wish, "reason": "For the thesis."});
    let answer = browser.change(POST, "/api/v1/requests", &new).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    answer.json()
}

async fn decide(browser: &Browser<'_>, request: &Value, is_granted: bool) -> StatusCode {
    let path = format!("/api/v1/requests/{}/decision", read(&request["id"]));
    let decision = json!({"is_granted": is_granted, "answer": "Good luck."});
    browser.change(POST, &path, &decision).await.status
}

/// Grants a request with a time of one's own.
async fn grant(browser: &Browser<'_>, request: &Value, qpu_seconds: f64) -> Answer {
    let path = format!("/api/v1/requests/{}/decision", read(&request["id"]));
    let decision = json!({"is_granted": true, "qpu_seconds": qpu_seconds});
    browser.change(POST, &path, &decision).await
}

/// The titles of what someone has not read.
async fn list_unread(browser: &Browser<'_>) -> Vec<String> {
    let notices = browser.get("/api/v1/notices?unread=true").await.json();
    let notices = notices["data"].as_array().unwrap().iter();
    notices.map(|notice| read(&notice["title"])).collect()
}

async fn list_projects(browser: &Browser<'_>) -> Vec<Value> {
    let projects = browser.get("/api/v1/projects").await.json();
    projects["data"].as_array().unwrap().clone()
}

fn read(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_project_that_is_granted_is_there() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;

    let wish = json!({"kind": "new-project", "name": "Notes", "qpu_seconds": 30.0});
    let request = ask_for(&ada, wish).await;
    assert_eq!(list_projects(&ada).await.len(), 1);
    assert_eq!(
        list_unread(&root).await,
        ["Project creation request for Notes"]
    );
    let to_decide = root
        .get("/api/v1/requests?to_decide=true&status=pending")
        .await;
    assert_eq!(to_decide.json()["data"][0]["email"], "ada@example.com");

    assert_eq!(decide(&ada, &request, true).await, StatusCode::FORBIDDEN);
    assert_eq!(decide(&root, &request, true).await, StatusCode::OK);
    assert_eq!(decide(&root, &request, false).await, StatusCode::CONFLICT);

    let path = format!("/api/v1/requests/{}", read(&request["id"]));
    let to_root = root.get(&path).await.json();
    assert_eq!(to_root["decided_by"], "root@example.com");
    // It is not said to someone who asks, as the owner of a project may be a stranger to them.
    assert_eq!(ada.get(&path).await.json()["decided_by"], Value::Null);

    let projects = list_projects(&ada).await;
    assert_eq!(projects[1]["name"], "Notes");
    assert_eq!(projects[1]["qpu_seconds"], 30.0);
    assert_eq!(list_unread(&root).await, [""; 0]);
    let told = ada.get("/api/v1/notices").await.json()["data"][0].clone();
    assert_eq!(told["title"], "Project creation request for Notes approved");
    assert_eq!(told["body"], "Time: 30 s\n\nGood luck.");
    let path = format!("/api/v1/notices/{}/read", read(&told["id"]));
    assert_eq!(
        root.change(POST, &path, &json!({})).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ada.change(POST, &path, &json!({})).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(list_unread(&ada).await, [""; 0]);
}

#[tokio::test]
async fn time_and_pulses_are_given_once_granted() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let project_id = read(&list_projects(&ada).await[0]["id"]);

    let time = json!({"kind": "time", "project_id": project_id, "qpu_seconds": 40.5});
    let declined = ask_for(&ada, time.clone()).await;
    let twice = json!({"wish": time, "reason": "Please."});
    assert_eq!(
        ada.change(POST, "/api/v1/requests", &twice).await.status,
        StatusCode::CONFLICT
    );
    assert_eq!(decide(&root, &declined, false).await, StatusCode::OK);
    assert_eq!(list_projects(&ada).await[0]["qpu_seconds"], 60.0);

    let granted = ask_for(&ada, time).await;
    let pulses = ask_for(&ada, json!({"kind": "pulses", "project_id": project_id})).await;
    assert_eq!(decide(&root, &granted, true).await, StatusCode::OK);
    assert_eq!(decide(&root, &pulses, true).await, StatusCode::OK);
    let project = list_projects(&ada).await[0].clone();
    assert_eq!(project["qpu_seconds"], 100.5);
    assert_eq!(project["is_pulse_allowed"], true);
}

#[tokio::test]
async fn storage_is_there_for_files_once_granted() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let project_id = read(&list_projects(&ada).await[0]["id"]);
    let files = format!("/api/v1/projects/{project_id}/files");
    let before = ada.get(&files).await.json()["max_bytes"].as_i64().unwrap();

    let storage = json!({"kind": "storage", "project_id": project_id, "bytes": 1024});
    let request = ask_for(&ada, storage).await;
    let title = list_unread(&root).await;
    let status = decide(&root, &request, true).await;
    let granted = ada.get(&files).await.json()["max_bytes"].clone();
    let path = format!("/api/v1/projects/{project_id}");
    let less = json!({"added_file_bytes": -24});
    let own = ada.change(Method::PATCH, &path, &less).await;
    let changed = root.change(Method::PATCH, &path, &less).await;

    assert!(title[0].starts_with("Storage request for "), "{title:?}");
    assert_eq!(status, StatusCode::OK);
    assert_eq!(granted, before + 1024);
    assert_eq!(own.status, StatusCode::FORBIDDEN);
    assert_eq!(changed.json()["extra_file_bytes"], 1000);
}

#[tokio::test]
async fn an_administrator_grants_another_time_than_was_asked_for() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let project_id = read(&list_projects(&ada).await[0]["id"]);

    let time = json!({"kind": "time", "project_id": project_id, "qpu_seconds": 40.0});
    let time = ask_for(&ada, time).await;
    let new = json!({"kind": "new-project", "name": "Notes", "qpu_seconds": 30.0});
    let new = ask_for(&ada, new).await;
    let time = grant(&root, &time, 15.5).await;
    let new = grant(&root, &new, 0.0).await;

    assert_eq!(time.status, StatusCode::OK, "{}", time.body);
    assert_eq!(time.json()["granted_qpu_seconds"], 15.5);
    assert_eq!(time.json()["wish"]["qpu_seconds"], 40.0);
    assert_eq!(new.json()["granted_qpu_seconds"], 0.0);
    let projects = list_projects(&ada).await;
    assert_eq!(projects[0]["qpu_seconds"], 75.5);
    assert_eq!(projects[1]["qpu_seconds"], 0.0);
    let told = ada.get("/api/v1/notices").await.json()["data"].clone();
    let told = told.as_array().unwrap().iter();
    let mut told: Vec<_> = told.map(|notice| read(&notice["body"])).collect();
    told.sort();
    assert_eq!(told, ["Time: 0 h", "Time: 15.5 s"]);
}

#[tokio::test]
async fn time_that_makes_no_sense_is_not_granted() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let project_id = read(&list_projects(&ada).await[0]["id"]);
    let time = json!({"kind": "time", "project_id": project_id, "qpu_seconds": 40.0});
    let time = ask_for(&ada, time).await;
    let pulses = ask_for(&ada, json!({"kind": "pulses", "project_id": project_id})).await;

    for (request, seconds) in [(&time, 0.0), (&time, -1.0), (&time, 1e12), (&pulses, 1.0)] {
        let answer = grant(&root, request, seconds).await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY, "{seconds}");
    }
    let path = format!("/api/v1/requests/{}/decision", read(&time["id"]));
    let declined = json!({"is_granted": false, "qpu_seconds": 1.0});
    let declined = root.change(POST, &path, &declined).await;
    let own = grant(&ada, &time, 1.0).await;
    let of_another = grant(&eve, &time, 1.0).await;

    assert_eq!(declined.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(own.status, StatusCode::FORBIDDEN);
    assert_eq!(of_another.status, StatusCode::NOT_FOUND);
    assert_eq!(list_projects(&ada).await[0]["qpu_seconds"], 60.0);
}

#[tokio::test]
async fn the_owner_of_a_project_decides_who_joins() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let new = json!({"name": "Notes", "owner_email": "ada@example.com"});
    let project = root.change(POST, "/api/v1/projects", &new).await.json();
    let wish = json!({"kind": "membership", "project_id": project["id"]});

    let request = ask_for(&eve, wish.clone()).await;
    assert_eq!(
        list_unread(&ada).await,
        ["Project access request for Notes", "You own Notes"]
    );
    assert_eq!(decide(&eve, &request, true).await, StatusCode::FORBIDDEN);
    assert_eq!(decide(&ada, &request, true).await, StatusCode::OK);
    assert_eq!(list_projects(&eve).await.len(), 2);

    // What is no concern of theirs, and the project that is Ada's alone, are not there.
    let time = json!({"kind": "time", "project_id": project["id"], "qpu_seconds": 1.0});
    let of_ada = ask_for(&ada, time).await;
    let path = format!("/api/v1/requests/{}", read(&of_ada["id"]));
    assert_eq!(eve.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(decide(&eve, &of_ada, true).await, StatusCode::NOT_FOUND);
    let own = list_projects(&ada).await;
    let own = own
        .iter()
        .find(|project| project["is_personal"] == true)
        .unwrap();
    let new = json!({"wish": {"kind": "membership", "project_id": own["id"]}, "reason": "Hi"});
    assert_eq!(
        eve.change(POST, "/api/v1/requests", &new).await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn an_administrator_lets_nobody_into_the_project_of_another() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let new = json!({"name": "Notes", "owner_email": "ada@example.com"});
    let project = root.change(POST, "/api/v1/projects", &new).await.json();
    let members = format!("/api/v1/projects/{}/members", read(&project["id"]));
    let wish = json!({"kind": "membership", "project_id": project["id"]});
    let own = ask_for(&root, wish.clone()).await;
    let of_eve = ask_for(&eve, wish).await;

    // Their own request is there, and that of another is no concern of theirs.
    assert_eq!(decide(&root, &own, true).await, StatusCode::FORBIDDEN);
    assert_eq!(decide(&root, &of_eve, true).await, StatusCode::NOT_FOUND);
    let waiting = root.get("/api/v1/requests?to_decide=true").await.json();
    assert_eq!(waiting["data"], json!([]));
    let invited = json!({"email": "root@example.com"});
    let added = root.change(POST, &members, &invited).await;
    assert_eq!(added.status, StatusCode::FORBIDDEN, "{}", added.body);
    assert_eq!(
        root.get(&members).await.json(),
        ada.get(&members).await.json()
    );

    assert_eq!(decide(&ada, &own, true).await, StatusCode::OK);
    assert_eq!(decide(&ada, &of_eve, true).await, StatusCode::OK);
    let member = format!("{members}/{}", read(&of_eve["user_id"]));
    let removed = root.change(DELETE, &member, &json!({})).await;
    assert_eq!(removed.status, StatusCode::FORBIDDEN, "{}", removed.body);
    assert_eq!(list_projects(&eve).await.len(), 2);
}

#[tokio::test]
async fn a_new_owner_hears_who_waits_to_join() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let ben = shared.sign_in("ben").await;
    let eve = shared.sign_in("eve").await;
    let new = json!({"name": "Notes", "owner_email": "ada@example.com"});
    let project = root.change(POST, "/api/v1/projects", &new).await.json();
    let wish = json!({"kind": "membership", "project_id": project["id"]});
    let request = ask_for(&eve, wish.clone()).await;
    let path = format!("/api/v1/projects/{}", read(&project["id"]));
    // Whoever was added without an answer to their request does not wait any more.
    let liv = shared.sign_in("liv").await;
    ask_for(&liv, wish).await;
    let email = json!({"email": "liv@example.com"});
    ada.change(POST, &format!("{path}/members"), &email).await;
    let ben_id = ben.get("/api/v1/me").await.json()["id"].clone();

    ada.change(Method::PATCH, &path, &json!({"owner_id": ben_id}))
        .await;

    assert_eq!(
        list_unread(&ben).await,
        ["Project access request for Notes", "You own Notes"]
    );
    assert_eq!(list_unread(&ada).await, ["You own Notes"]);
    assert_eq!(decide(&ben, &request, true).await, StatusCode::OK);
}

#[tokio::test]
async fn a_request_that_is_taken_back_is_not_granted() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let wish = json!({"kind": "new-project", "name": "Notes", "qpu_seconds": 1.0});
    let request = ask_for(&ada, wish).await;
    let path = format!("/api/v1/requests/{}", read(&request["id"]));

    assert_eq!(
        root.change(DELETE, &path, &json!({})).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        ada.change(DELETE, &path, &json!({})).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(decide(&root, &request, true).await, StatusCode::CONFLICT);
    assert_eq!(list_unread(&root).await, [""; 0]);
    assert_eq!(list_projects(&ada).await.len(), 1);
}

#[tokio::test]
async fn nobody_floods_the_administrators_with_requests() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let ask = async |name: &str| {
        let wish = json!({"kind": "new-project", "name": name, "qpu_seconds": 1.0});
        let new = json!({"wish": wish, "reason": "It is for my thesis."});
        ada.change(POST, "/api/v1/requests", &new).await
    };
    let names: Vec<String> = (0..25).map(|number| format!("Notes {number}")).collect();

    let first = ask(&names[0]).await;
    let same = ask(&names[0]).await;
    let more = futures_util::future::join_all(names[1..].iter().map(|name| ask(name))).await;

    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    assert!(same.body.contains("already"), "{}", same.body);
    let (made, refused): (Vec<_>, Vec<_>) =
        (more.iter()).partition(|one| one.status == StatusCode::CREATED);
    assert_eq!((made.len(), refused.len()), (19, 5));
    assert!(refused.iter().all(|one| one.body.contains("tomorrow")));
}

#[tokio::test]
async fn nobody_floods_another_with_notices_of_a_project() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let new = json!({"name": "Buy now", "owner_email": "eve@example.com"});
    let project = root.change(POST, "/api/v1/projects", &new).await.json();
    let members = format!("/api/v1/projects/{}/members", read(&project["id"]));

    for _ in 0..8 {
        let ada = json!({"email": "ada@example.com"});
        let added = eve.change(POST, &members, &ada).await;
        assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);
        let member = format!("{members}/{}", read(&added.json()["user_id"]));
        let removed = eve.change(DELETE, &member, &json!({})).await;
        assert_eq!(removed.status, StatusCode::NO_CONTENT, "{}", removed.body);
    }

    assert_eq!(list_unread(&ada).await.len(), 10);
}

#[tokio::test]
async fn an_announcement_reaches_whom_it_is_for_while_it_lasts() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let announce = async |more: Value| {
        let mut new = json!({"title": "The fridge warms up", "body": "Until Monday."});
        new.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        root.change(POST, "/api/v1/notices", &new).await
    };

    let forbidden = ada
        .change(POST, "/api/v1/notices", &json!({"title": "a", "body": "b"}))
        .await;
    assert_eq!(forbidden.status, StatusCode::FORBIDDEN);
    let wrong = json!({"title": "For Ada", "emails": ["ada@example.com", "nobody@example.com"]});
    assert_eq!(announce(wrong).await.status, StatusCode::NOT_FOUND);
    announce(json!({"title": "Later", "starts_at": "2999-01-01T00:00:00Z"})).await;
    announce(json!({"title": "Over", "starts_at": "2020-01-01T00:00:00Z", "ends_at": "2020-01-02T00:00:00Z"})).await;
    let twice = json!({"title": "For Ada", "emails": ["ada@example.com", "Ada@example.com"]});
    announce(twice).await;
    // The newest is first, by the millisecond.
    tokio::time::sleep(Duration::from_millis(2)).await;
    let everyone = announce(json!({})).await.json()[0]["id"].clone();

    assert_eq!(list_unread(&ada).await, ["The fridge warms up", "For Ada"]);
    assert_eq!(list_unread(&eve).await, ["The fridge warms up"]);
    ada.change(POST, "/api/v1/notices/read", &json!({})).await;
    assert_eq!(list_unread(&ada).await, [""; 0]);
    assert_eq!(list_unread(&eve).await.len(), 1);
    let path = format!("/api/v1/notices/{}", read(&everyone));
    assert_eq!(
        root.change(DELETE, &path, &json!({})).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(list_unread(&eve).await, [""; 0]);
}

#[tokio::test]
async fn an_administrator_lists_what_is_announced_to_anyone_at_any_time() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let ada_id = ada.get("/api/v1/me").await.json()["id"].clone();
    for new in [
        json!({"title": "Later", "body": "a", "starts_at": "2999-01-01T00:00:00Z"}),
        json!({"title": "For Ada", "body": "b", "emails": ["ada@example.com"]}),
        json!({"title": "Over", "body": "c", "starts_at": "2020-01-01T00:00:00Z", "ends_at": "2020-01-02T00:00:00Z"}),
    ] {
        let announced = root.change(POST, "/api/v1/notices", &new).await;
        assert_eq!(announced.status, StatusCode::CREATED, "{}", announced.body);
    }

    let path = "/api/v1/notices?all=true";
    let found = root.get(path).await.json()["data"].clone();
    let refused = ada.get(path).await;

    let found: Vec<_> = found.as_array().unwrap().iter().collect();
    let titles: Vec<_> = found.iter().map(|notice| read(&notice["title"])).collect();
    assert_eq!(titles, ["Later", "For Ada", "Over"]);
    assert_eq!(found[0]["user_id"], Value::Null);
    assert_eq!(found[1]["user_id"], ada_id);
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn one_chooses_which_mail_one_gets_but_for_that_of_ones_account() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;

    let choice = json!({"refused": ["time", "account"]});
    let chosen = ada.change(PUT, "/api/v1/me/mail", &choice).await;

    assert_eq!(
        chosen.json(),
        json!({"is_sent": false, "refused": ["time"]})
    );
    assert_eq!(
        ada.get("/api/v1/me/mail").await.json(),
        json!({"is_sent": false, "refused": ["time"]})
    );
}

#[tokio::test]
async fn whoever_has_the_id_of_a_project_learns_its_name_and_no_more() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let own = ada.get("/api/v1/projects").await.json()["data"][0]["id"].clone();
    let new = json!({"name": "Qubits", "owner_email": "ada@example.com"});
    let project = root.change(POST, "/api/v1/projects", &new).await;
    let id = project.json()["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/projects/{id}");
    let ask = async |id: &str| eve.get(&format!("/api/v1/projects/{id}/name")).await;

    let open = ask(&id).await;
    // Its name is Ada's email.
    let personal = ask(own.as_str().unwrap()).await;
    let absent = ask("00000000-0000-4000-8000-000000000000").await;
    let close = json!({"is_active": false});
    root.change(Method::PATCH, &path, &close).await;
    let closed = ask(&id).await;

    assert_eq!(open.json(), json!({"id": id, "name": "Qubits"}));
    assert_eq!(absent.status, StatusCode::NOT_FOUND);
    for refused in [personal, closed] {
        assert_eq!(
            (refused.status, &refused.body),
            (absent.status, &absent.body)
        );
    }
}
