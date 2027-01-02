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

//! Users, projects and tokens, as their owners and others ask for them.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::utils::browser::{Browser, SharedCloud};

const POST: Method = Method::POST;
const PATCH: Method = Method::PATCH;
const DELETE: Method = Method::DELETE;

async fn create_project(root: &Browser<'_>, name: &str, owner: &str) -> String {
    let new =
        json!({"name": name, "owner_email": format!("{owner}@example.com"), "qpu_seconds": 10.5});
    let answer = root.change(POST, "/api/v1/projects", &new).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    answer.json()["id"].as_str().unwrap().to_owned()
}

async fn get_id(browser: &Browser<'_>) -> String {
    let me = browser.get("/api/v1/me").await.json();
    me["id"].as_str().unwrap().to_owned()
}

/// Has the owner of a project add someone new to it, and gives their id.
async fn add_member(shared: &SharedCloud, owner: &Browser<'_>, id: &str, name: &str) -> String {
    let member = shared.sign_in(name).await;
    let members = format!("/api/v1/projects/{id}/members");
    let email = json!({"email": format!("{name}@example.com")});
    let added = owner.change(POST, &members, &email).await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);
    get_id(&member).await
}

#[tokio::test]
async fn only_an_administrator_rules_over_users_and_time() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let root = shared.sign_in("root").await;
    let ada_id = ada.get("/api/v1/me").await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let user = format!("/api/v1/users/{ada_id}");
    let own = ada.get("/api/v1/projects").await.json()["data"][0].clone();
    let project = format!("/api/v1/projects/{}", own["id"].as_str().unwrap());
    let rise = json!({"is_admin": true});
    // What stays as it is may be told as well.
    let more_time = json!({"added_qpu_seconds": 5, "owner_id": ada_id});

    assert_eq!(
        (own["is_personal"].clone(), own["qpu_seconds"].clone()),
        (json!(true), json!(60.0))
    );
    for refused in [
        ada.get("/api/v1/users").await,
        ada.get("/api/v1/projects?all=true").await,
        ada.change(PATCH, &user, &rise).await,
        ada.change(
            POST,
            "/api/v1/projects",
            &json!({"name": "Mine", "owner_email": "ada@example.com"}),
        )
        .await,
        ada.change(PATCH, &project, &more_time).await,
    ] {
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
    }
    assert_eq!(
        root.change(PATCH, &project, &more_time).await.json()["qpu_seconds"],
        65.0
    );
    assert_eq!(
        root.change(PATCH, &user, &rise).await.json()["is_admin"],
        true
    );
    assert_eq!(
        ada.get("/api/v1/users?email=ada").await.json()["data"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn a_project_is_its_members_and_its_owner_rules_over_it() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let ben = shared.sign_in("ben").await;
    let eve = shared.sign_in("eve").await;
    let root = shared.sign_in("root").await;
    let project = format!(
        "/api/v1/projects/{}",
        create_project(&root, "Notes", "ada").await
    );
    let members = format!("{project}/members");
    let ben_id = ben.get("/api/v1/me").await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let rename = json!({"name": "Notes on the engine"});

    let added = ada
        .change(POST, &members, &json!({"email": "Ben@example.com"}))
        .await;
    assert_eq!(
        (added.status, added.json()["user_id"].clone()),
        (StatusCode::CREATED, json!(ben_id))
    );

    assert_eq!(ben.get(&members).await.json().as_array().unwrap().len(), 2);
    assert_eq!(
        ben.change(PATCH, &project, &rename).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        ben.change(DELETE, &project, &json!({})).await.status,
        StatusCode::FORBIDDEN
    );
    for hidden in [
        eve.get(&project).await,
        eve.get(&members).await,
        eve.change(PATCH, &project, &rename).await,
        eve.change(DELETE, &project, &json!({})).await,
        eve.change(POST, &members, &json!({"email": "eve@example.com"}))
            .await,
        eve.change(DELETE, &format!("{members}/{ben_id}"), &json!({}))
            .await,
    ] {
        assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
    }
    assert_eq!(
        ada.change(PATCH, &project, &rename).await.json()["name"],
        "Notes on the engine"
    );
    let left = ben
        .change(DELETE, &format!("{members}/{ben_id}"), &json!({}))
        .await;
    assert_eq!(left.status, StatusCode::NO_CONTENT);
    assert_eq!(ben.get(&project).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        ada.change(DELETE, &project, &json!({})).await.status,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn an_administrator_neither_renames_a_project_nor_chooses_its_owner() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let id = create_project(&root, "Notes", "ada").await;
    let project = format!("/api/v1/projects/{id}");
    let root_id = get_id(&root).await;
    let ben_id = add_member(&shared, &ada, &id, "ben").await;
    let change = async |what: Value| root.change(PATCH, &project, &what).await;

    for refused in [
        json!({"name": "Mine"}),
        json!({"description": "Mine"}),
        json!({"owner_id": root_id}),
        json!({"owner_id": ben_id}),
    ] {
        let answer = change(refused).await;
        assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
    }
    let disabled = change(json!({"is_active": false, "added_qpu_seconds": 5})).await;
    assert_eq!(disabled.status, StatusCode::OK, "{}", disabled.body);
    let new = json!({"name": "Notes 2", "owner_id": ben_id});
    let renamed = ada.change(PATCH, &project, &new).await.json();
    assert_eq!(
        (&renamed["name"], &renamed["owner_id"]),
        (&new["name"], &new["owner_id"])
    );
}

#[tokio::test]
async fn a_project_whose_owner_is_disabled_gets_another_of_its_members() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let id = create_project(&root, "Notes", "ada").await;
    let project = format!("/api/v1/projects/{id}");
    let ben_id = add_member(&shared, &ada, &id, "ben").await;
    let eve_id = add_member(&shared, &ada, &id, "eve").await;
    let (root_id, ada_id) = (get_id(&root).await, get_id(&ada).await);
    for user_id in [&ada_id, &eve_id] {
        let user = format!("/api/v1/users/{user_id}");
        root.change(PATCH, &user, &json!({"is_active": false}))
            .await;
    }

    for refused in [&root_id, &eve_id] {
        let answer = root
            .change(PATCH, &project, &json!({"owner_id": refused}))
            .await;
        assert_eq!(answer.status, StatusCode::CONFLICT, "{}", answer.body);
    }
    let given = root
        .change(PATCH, &project, &json!({"owner_id": ben_id}))
        .await;
    assert_eq!(given.json()["owner_id"], json!(ben_id), "{}", given.body);
    let again = root
        .change(PATCH, &project, &json!({"owner_id": ada_id}))
        .await;
    assert_eq!(again.status, StatusCode::FORBIDDEN, "{}", again.body);
    // Nothing keeps them from being deleted any more.
    let user = format!("/api/v1/users/{ada_id}");
    let deleted = root.change(DELETE, &user, &json!({})).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.body);
}

#[tokio::test]
async fn a_token_does_what_it_is_for_and_makes_no_others() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let project = ada.get("/api/v1/projects").await.json()["data"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let own = ada.create_token(None).await;
    let for_jobs = ada.create_token(Some(&project)).await;
    let new = axum::http::Request::post("/api/v1/tokens")
        .header("authorization", format!("Bearer {own}"));
    let new = shared
        .cloud
        .send(new.body(axum::body::Body::empty()).unwrap())
        .await;

    assert_eq!(
        shared.cloud.get_with(&own, "/api/v1/me").await.status,
        StatusCode::OK
    );
    assert_eq!(
        shared.cloud.get_with(&for_jobs, "/api/v1/me").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        shared
            .cloud
            .get_with("qrace_invented", "/api/v1/me")
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(new.status, StatusCode::FORBIDDEN);

    let listed = ada.get("/api/v1/tokens").await;
    assert!(
        !listed.body.contains(&own) && !listed.body.contains("secret"),
        "{}",
        listed.body
    );
    for token in listed.json()["data"].as_array().unwrap() {
        let path = format!("/api/v1/tokens/{}", token["id"].as_str().unwrap());
        assert_eq!(
            ada.change(DELETE, &path, &json!({})).await.status,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(
        shared.cloud.get_with(&own, "/api/v1/me").await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn what_makes_no_sense_is_refused_with_a_reason() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let project = json!({"name": "Notes", "owner_email": "root@example.com"});
    let with = |name: &str, value: Value| {
        let mut changed = project.clone();
        changed[name] = value;
        changed
    };

    for (path, body, word) in [
        ("/api/v1/projects", with("name", json!(" ")), "name"),
        (
            "/api/v1/projects",
            with("name", json!("a".repeat(101))),
            "name",
        ),
        (
            "/api/v1/projects",
            with("qpu_seconds", json!(-1)),
            "seconds",
        ),
        ("/api/v1/projects", with("colour", json!("red")), "colour"),
        (
            "/api/v1/tokens",
            json!({"title": "laptop", "days": 0}),
            "days",
        ),
        (
            "/api/v1/tokens",
            json!({"title": "laptop", "days": 366}),
            "days",
        ),
    ] {
        let answer = root.change(POST, path, &body).await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(
            answer.json()["detail"].as_str().unwrap().contains(word),
            "{}",
            answer.body
        );
    }
    for query in ["skip=-1", "limit=0", "limit=201", "limit=many"] {
        let answer = root.get(&format!("/api/v1/projects?{query}")).await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
    }
}

#[tokio::test]
async fn the_longest_life_of_a_token_is_told_before_one_is_made() {
    let shared = SharedCloud::start_with("accounts.max_token_days = 10\n").await;
    let ada = shared.sign_in("ada").await;
    let create = async |days: u64| {
        let new = json!({"title": "laptop", "days": days});
        ada.change(POST, "/api/v1/tokens", &new).await.status
    };

    let rules = ada.get("/api/v1/token-rules").await.json();

    let max_days = rules["max_days"].as_u64().unwrap();
    assert_eq!(create(max_days).await, StatusCode::CREATED);
    assert_eq!(create(max_days + 1).await, StatusCode::UNPROCESSABLE_ENTITY);
}
