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

//! Changes, told while someone looks.

use std::time::Duration;

use axum::http::{Method, StatusCode};
use chrono::{TimeDelta, Utc};
use futures_util::StreamExt;
use serde_json::json;

use crate::utils::browser::{SharedCloud, read_change, watch};

#[tokio::test]
async fn someone_who_looks_is_told_of_their_own_changes_only() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let address = shared.cloud.serve().await;

    assert_eq!(
        watch(address, "none").await.status(),
        StatusCode::UNAUTHORIZED
    );
    let mut of_ada = watch(address, &ada.cookie).await.bytes_stream();
    let mut of_root = watch(address, &root.cookie).await.bytes_stream();
    let new = json!({"title": "Hello", "body": "Ada", "emails": ["ada@example.com"]});
    root.change(Method::POST, "/api/v1/notices", &new).await;

    let heard = of_ada.next().await.unwrap().unwrap();
    assert_eq!(read_change(&heard), json!({"kind": "notice"}));
    let nothing = tokio::time::timeout(Duration::from_millis(200), of_root.next()).await;
    assert!(nothing.is_err(), "{nothing:?}");
}

#[tokio::test]
async fn nobody_holds_all_connections() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let address = shared.cloud.serve().await;
    let mut open = Vec::new();
    for _ in 0..20 {
        let answer = watch(address, &ada.cookie).await;
        assert_eq!(answer.status(), StatusCode::OK);
        open.push(answer);
    }

    assert_eq!(
        watch(address, &ada.cookie).await.status(),
        StatusCode::CONFLICT
    );
    assert_eq!(watch(address, &eve.cookie).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn the_members_of_a_project_hear_of_its_changes_and_others_do_not() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let eve_id = eve.get("/api/v1/me").await.json()["id"].clone();
    let new = json!({"name": "Qubits", "owner_email": "ada@example.com"});
    let project = root.change(Method::POST, "/api/v1/projects", &new).await;
    let id = project.json()["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/projects/{id}");
    let member = format!("{path}/members/{}", eve_id.as_str().unwrap());
    let address = shared.cloud.serve().await;
    let mut of_ada = watch(address, &ada.cookie).await.bytes_stream();
    let mut of_eve = watch(address, &eve.cookie).await.bytes_stream();

    let time = json!({"added_qpu_seconds": 5.0});
    let nothing = json!({});
    root.change(Method::PATCH, &path, &time).await;
    let email = json!({"email": "eve@example.com"});
    ada.change(Method::POST, &format!("{path}/members"), &email)
        .await;
    ada.change(Method::DELETE, &member, &nothing).await;
    root.change(Method::DELETE, &path, &nothing).await;

    let told = json!({"kind": "project", "id": id});
    for _ in 0..4 {
        assert_eq!(read_change(&of_ada.next().await.unwrap().unwrap()), told);
    }
    // Eve has a notice too of each change to her place, but hears nothing of the time and of the end.
    let mut heard = Vec::new();
    while let Ok(event) = tokio::time::timeout(Duration::from_millis(200), of_eve.next()).await {
        heard.push(read_change(&event.unwrap().unwrap()));
    }
    let count = heard.iter().filter(|change| **change == told).count();
    assert_eq!((count, heard.len()), (2, 4), "{heard:?}");
}

#[tokio::test]
async fn the_members_of_a_project_hear_that_one_leaves_by_themselves() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let bob = shared.sign_in("bob").await;
    let eve_id = eve.get("/api/v1/me").await.json()["id"].clone();
    let new = json!({"name": "Qubits", "owner_email": "ada@example.com"});
    let project = root.change(Method::POST, "/api/v1/projects", &new).await;
    let id = project.json()["id"].as_str().unwrap().to_owned();
    let members = format!("/api/v1/projects/{id}/members");
    for name in ["eve", "bob"] {
        let email = json!({"email": format!("{name}@example.com")});
        ada.change(Method::POST, &members, &email).await;
    }
    let address = shared.cloud.serve().await;
    let mut of_ada = watch(address, &ada.cookie).await.bytes_stream();
    let nothing = json!({});
    let told = json!({"kind": "project", "id": id});

    let place = format!("{members}/{}", eve_id.as_str().unwrap());
    // Eve leaves the project, and Bob the cloud.
    for (user, path) in [(&eve, &*place), (&bob, "/api/v1/me")] {
        let left = user.change(Method::DELETE, path, &nothing).await;
        assert_eq!(left.status, StatusCode::NO_CONTENT, "{}", left.body);
        assert_eq!(read_change(&of_ada.next().await.unwrap().unwrap()), told);
    }
}

#[tokio::test]
async fn one_who_is_granted_a_project_hears_of_it() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let wish = json!({"kind": "new-project", "name": "Notes", "qpu_seconds": 1.0});
    let new = json!({"wish": wish, "reason": "For the thesis."});
    let request = ada.change(Method::POST, "/api/v1/requests", &new).await;
    let id = request.json()["id"].as_str().unwrap().to_owned();
    let address = shared.cloud.serve().await;
    let mut of_ada = watch(address, &ada.cookie).await.bytes_stream();

    let path = format!("/api/v1/requests/{id}/decision");
    let grant = json!({"is_granted": true});
    root.change(Method::POST, &path, &grant).await;

    let heard = read_change(&of_ada.next().await.unwrap().unwrap());
    let projects = ada.get("/api/v1/projects").await.json();
    let projects = projects["data"].as_array().unwrap();
    let made = projects.iter().find(|project| project["name"] == "Notes");
    assert_eq!(heard, json!({"kind": "project", "id": made.unwrap()["id"]}));
}

#[tokio::test]
async fn someone_who_looks_hears_that_an_announcement_starts_and_ends() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let address = shared.cloud.serve().await;
    let starts_at = Utc::now() + TimeDelta::milliseconds(300);
    let ends_at = starts_at + TimeDelta::milliseconds(300);
    let new =
        json!({"title": "Service", "body": "Soon", "starts_at": starts_at, "ends_at": ends_at});
    let announced = root.change(Method::POST, "/api/v1/notices", &new).await;
    assert_eq!(announced.status, StatusCode::CREATED, "{}", announced.body);
    let mut of_ada = watch(address, &ada.cookie).await.bytes_stream();

    let mut heard = Vec::new();
    for time in [Utc::now(), starts_at, ends_at] {
        let wait = (time - Utc::now()).to_std().unwrap_or_default();
        tokio::time::sleep(wait + Duration::from_millis(5)).await;
        shared.cloud.cloud.tell_what_changed().await;
        let event = tokio::time::timeout(Duration::from_millis(100), of_ada.next()).await;
        heard.push(
            event
                .ok()
                .map(|event| read_change(&event.unwrap().unwrap())),
        );
    }

    let notice = Some(json!({"kind": "notice"}));
    assert_eq!(heard, [None, notice.clone(), notice]);
}

#[tokio::test]
async fn one_hears_in_every_tab_what_one_reads_and_what_another_decides() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let bob = shared.sign_in("bob").await;
    let ada = shared.sign_in("ada").await;
    let bob_id = bob.get("/api/v1/me").await.json()["id"].clone();
    let path = format!("/api/v1/users/{}", bob_id.as_str().unwrap());
    root.change(Method::PATCH, &path, &json!({"is_admin": true}))
        .await;
    let wish = json!({"kind": "new-project", "name": "Notes", "qpu_seconds": 1.0});
    let new = json!({"wish": wish, "reason": "For the thesis."});
    let request = ada.change(Method::POST, "/api/v1/requests", &new).await;
    let id = request.json()["id"].as_str().unwrap().to_owned();
    let address = shared.cloud.serve().await;
    let mut of_root = watch(address, &root.cookie).await.bytes_stream();
    let nothing = json!({});
    let told = json!({"kind": "notice"});

    root.change(Method::POST, "/api/v1/notices/read", &nothing)
        .await;
    assert_eq!(read_change(&of_root.next().await.unwrap().unwrap()), told);

    let path = format!("/api/v1/requests/{id}/decision");
    let decline = json!({"is_granted": false});
    bob.change(Method::POST, &path, &decline).await;
    assert_eq!(read_change(&of_root.next().await.unwrap().unwrap()), told);
}
