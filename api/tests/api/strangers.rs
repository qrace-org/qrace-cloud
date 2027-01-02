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

//! What is not there for those who may not see it, on every route.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::utils::browser::SharedCloud;
use crate::utils::runner::{Socket, describe_device};

const POST: Method = Method::POST;

#[tokio::test]
async fn nothing_of_anyone_is_shown_to_a_stranger() {
    let shared = SharedCloud::start().await;
    let description: Value = shared.cloud.get("/api/v1/openapi.json").await.json();
    let open = [
        "/health",
        "/auth/providers",
        "/auth/{provider}/login",
        "/auth/{provider}/callback",
        "/auth/sign-in",
        "/public-key",
        "/privacy",
        "/registrations",
    ];
    let mut count = 0;
    for (path, methods) in description["paths"].as_object().unwrap() {
        if open.contains(&path.as_str()) {
            continue;
        }
        for method in methods.as_object().unwrap().keys() {
            let method: Method = method.to_uppercase().parse().unwrap();
            let request = axum::http::Request::builder()
                .method(method.clone())
                .uri(format!("/api/v1{path}"))
                .body(axum::body::Body::empty());
            let answer = shared.cloud.send(request.unwrap()).await;
            assert_eq!(
                answer.status,
                StatusCode::UNAUTHORIZED,
                "{method} {path}: {}",
                answer.body
            );
            count += 1;
        }
    }
    assert!(count >= 15, "{count} routes were asked");
}

#[tokio::test]
async fn what_is_one_persons_is_not_there_for_another() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let mut events = Socket::open(address, "ws", "loke").await.unwrap();
    events.tell("initialized", describe_device("loke")).await;
    let ada = shared.sign_in("ada").await;
    let _link = Socket::open(address, "links", "loke").await.unwrap();
    ada.wait_for_loke(true).await;
    let eve = shared.sign_in("eve").await;
    let ada_id = read_text(&ada.get("/api/v1/me").await.json()["id"]);
    let project = read_text(&ada.get("/api/v1/projects").await.json()["data"][0]["id"]);
    ada.create_token(None).await;
    let token = read_text(&ada.get("/api/v1/tokens").await.json()["data"][0]["id"]);
    let create = async |path: &str, new: Value, id: &str| {
        let answer = ada.change(POST, path, &new).await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        read_text(&answer.json()[id])
    };
    let new = json!({"device": "loke", "project_id": project});
    let job = create("/api/v1/jobs", new, "job_id").await;
    let new = json!({"path": "pairs/bell.qasm"});
    let file = create(&format!("/api/v1/projects/{project}/files"), new, "id").await;
    let versions = format!("/api/v1/projects/{project}/files/{file}/versions");
    let version = create(&versions, json!({}), "id").await;
    let wish = json!({"kind": "pulses", "project_id": project});
    let new = json!({"wish": wish, "reason": "Please."});
    let request = create("/api/v1/requests", new, "id").await;
    let root = shared.sign_in("root").await;
    let new = json!({"title": "For Ada", "body": "Hello.", "emails": ["ada@example.com"]});
    let told = root.change(POST, "/api/v1/notices", &new).await.json();
    let notice = read_text(&told[0]["id"]);

    let description: Value = shared.cloud.get("/api/v1/openapi.json").await.json();
    let mut count = 0;
    for (path, methods) in description["paths"].as_object().unwrap() {
        let id = match path.split('/').nth(1).unwrap() {
            "projects" => &project,
            "tokens" => &token,
            "jobs" => &job,
            "requests" => &request,
            "notices" => &notice,
            "users" => &ada_id,
            _ => continue,
        };
        if !path.contains("{id}") {
            continue;
        }
        let filled = path
            .replace("{id}", id)
            .replace("{user_id}", &ada_id)
            .replace("{file_id}", &file)
            .replace("{version_id}", &version);
        for method in methods.as_object().unwrap().keys() {
            let method: Method = method.to_uppercase().parse().unwrap();
            let body = write_body(path, &method);
            let filled = format!("/api/v1{filled}?folder=pairs&since=0");
            let answer = eve.change(method.clone(), &filled, &body).await;
            let is_for_administrators = ["/users/{id}", "/notices/{id}"].contains(&path.as_str());
            let expected = if is_for_administrators {
                StatusCode::FORBIDDEN
            } else {
                StatusCode::NOT_FOUND
            };
            assert_eq!(answer.status, expected, "{method} {path}: {}", answer.body);
            count += 1;
        }
    }
    assert!(count >= 18, "{count} routes were asked");
}

/// What a route asks for, so that it is not the request that is refused.
fn write_body(path: &str, method: &Method) -> Value {
    let name = path.rsplit('/').next().unwrap();
    match (name, method) {
        ("files", &Method::PATCH) => json!({"folder": "pairs", "path": "triples"}),
        ("files" | "{file_id}", _) => json!({"path": "bell.qasm"}),
        ("content", _) => json!({"content": ""}),
        ("changes", _) => json!({"client_id": "a", "revision": 0, "changes": []}),
        ("cursor", _) => json!({"client_id": "a"}),
        ("decision", _) => json!({"is_granted": true}),
        ("members", _) => json!({"email": "eve@example.com"}),
        _ => json!({}),
    }
}

fn read_text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}
