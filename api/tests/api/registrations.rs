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

//! How a device is added, how its runner registers, and how it goes.

use axum::http::{Method, StatusCode};
use qrace_cloud::services::devices::DeviceKey;
use serde_json::{Value, json};

use crate::utils::browser::{Browser, SharedCloud};
use crate::utils::runner::{PUBLIC_KEY, Socket, describe_device, sign_as};

const POST: Method = Method::POST;
const DEVICES: &str = "/api/v1/devices";
const LOKE: &str = "/api/v1/devices/loke";
/// A key other than that of the runners here.
const ANOTHER_KEY: &str = include_str!("../fixtures/cloud.pem");

/// What a runner sends to register with what an administrator was given.
fn write_registration(created: &Value) -> Value {
    write_registration_as("loke", PUBLIC_KEY, created)
}

/// What the runner with the key of a name sends.
fn write_registration_as(name: &str, public_key: &str, created: &Value) -> Value {
    let token = created["token"].as_str().unwrap();
    let runner = DeviceKey::parse(public_key).unwrap().fingerprint();
    let cloud = created["fingerprint"].as_str().unwrap();
    json!({
        "token": token,
        "public_key": public_key,
        "signature": sign_as(name, &format!("register|{token}|{runner}|{cloud}")),
    })
}

/// Registers a runner, which has no login, and gives the status and what it is told.
async fn register(shared: &SharedCloud, registration: &Value) -> (StatusCode, Value) {
    let answer = shared
        .cloud
        .send_with("", POST, "/api/v1/registrations", registration)
        .await;
    (answer.status, answer.json())
}

/// Adds a device, and gives what its runner needs.
async fn add(root: &Browser<'_>, name: &str) -> Value {
    let answer = root.change(POST, DEVICES, &json!({"name": name})).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    answer.json()
}

#[tokio::test]
async fn a_device_is_there_once_its_runner_has_registered() {
    let shared = SharedCloud::start().await;
    let address = shared.cloud.serve().await;
    let root = shared.sign_in("root").await;

    let created = add(&root, "loke").await;
    let before = root.get(DEVICES).await.json();
    let refused = Socket::open(address, "links", "loke").await.is_err();
    let (status, told) = register(&shared, &write_registration(&created)).await;

    assert_eq!((&before["data"], refused), (&json!([]), true));
    assert_eq!(status, StatusCode::OK, "{told}");
    assert_eq!(told["device"], "loke");
    let device = root.get(LOKE).await.json();
    assert_eq!(device["is_online"], false);
    let _link = Socket::open(address, "links", "loke").await.unwrap();
    root.wait_for_loke(true).await;
}

#[tokio::test]
async fn a_token_works_once_for_a_while_and_only_until_the_next_is_made() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let replaced = add(&root, "loke").await;
    let used = add(&root, "loke").await;
    let old = add(&root, "thor").await;
    shared
        .cloud
        .run_sql("UPDATE registration_tokens SET expires_at = 0 WHERE device = 'thor'")
        .await;
    let (status, _) = register(&shared, &write_registration(&used)).await;
    assert_eq!(status, StatusCode::OK);

    let mut unknown = used.clone();
    unknown["token"] = json!("qrace_reg_loke.guessed");
    let mut answers = Vec::new();
    for created in [&replaced, &used, &old, &unknown] {
        answers.push(register(&shared, &write_registration(created)).await);
    }

    assert_eq!(answers[0].0, StatusCode::FORBIDDEN);
    assert!(
        answers.iter().all(|answer| answer == &answers[0]),
        "{answers:?}"
    );
}

#[tokio::test]
async fn a_signature_is_of_one_token_one_key_and_one_cloud() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let created = add(&root, "loke").await;
    let good = write_registration(&created);
    let of_another_cloud = write_registration(&json!({
        "token": created["token"], "fingerprint": "0".repeat(64),
    }));
    let mut with_another_key = good.clone();
    with_another_key["public_key"] = json!(ANOTHER_KEY);
    let mut with_no_key = good.clone();
    with_no_key["public_key"] = json!("no key");

    for bad in [of_another_cloud, with_another_key, with_no_key] {
        let (status, told) = register(&shared, &bad).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{told}");
    }

    // None of them has used the token up.
    assert_eq!(register(&shared, &good).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_new_runner_takes_the_place_of_the_old_one_when_it_registers() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let root = shared.sign_in("root").await;
    let _link = Socket::open(address, "links", "loke").await.unwrap();
    let mut events = Socket::open(address, "ws", "loke").await.unwrap();
    events.tell("initialized", describe_device("loke")).await;
    root.wait_for_loke(true).await;

    let path = format!("{LOKE}/token");
    let created = root.change(POST, &path, &json!({})).await.json();
    let meanwhile = root.get(LOKE).await.json();
    register(
        &shared,
        &write_registration_as("cloud", ANOTHER_KEY, &created),
    )
    .await;

    assert_eq!(meanwhile["is_online"], true);
    let device = root.wait_for_loke(false).await;
    assert_ne!(device["registered_at"], meanwhile["registered_at"]);
    assert_eq!(device["number_of_qubits"], 2, "what is known of it stays");
    assert!(events.is_closed().await);
    let old = Socket::open(address, "links", "loke").await;
    assert!(old.is_err(), "the key before is of no use");
}

#[tokio::test]
async fn of_two_runners_with_one_token_one_registers() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let registration = write_registration(&add(&root, "loke").await);

    let answers = tokio::join!(
        register(&shared, &registration),
        register(&shared, &registration)
    );

    let mut statuses = [answers.0.0, answers.1.0];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::FORBIDDEN]);
}

#[tokio::test]
async fn a_token_is_of_no_use_once_its_maker_is_no_administrator() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let created = add(&root, "loke").await;
    shared.cloud.run_sql("UPDATE users SET is_admin = 0").await;

    let (status, _) = register(&shared, &write_registration(&created)).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_deleted_device_loses_its_runner_and_its_open_jobs_fail() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let root = shared.sign_in("root").await;
    let _link = Socket::open(address, "links", "loke").await.unwrap();
    root.wait_for_loke(true).await;
    let project = root.get("/api/v1/projects").await.json()["data"][0]["id"].clone();
    let new = json!({"device": "loke", "project_id": project});
    let job = root.change(POST, "/api/v1/jobs", &new).await.json();

    let deleted = root.change(Method::DELETE, LOKE, &json!({})).await.status;

    assert_eq!(deleted, StatusCode::NO_CONTENT);
    assert_eq!(root.get(LOKE).await.status, StatusCode::NOT_FOUND);
    assert!(Socket::open(address, "links", "loke").await.is_err());
    let path = format!("/api/v1/jobs/{}", job["job_id"].as_str().unwrap());
    let job = root.get(&path).await.json();
    assert_eq!(job["status"], "failed", "{job}");
    // Another of its name would take the job over.
    let again = root.change(POST, DEVICES, &json!({"name": "loke"})).await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{}", again.body);
}

#[tokio::test]
async fn a_deletion_that_broke_off_is_finished_later() {
    let shared = SharedCloud::start_with_devices("", &["loke", "thor"]).await;
    let address = shared.cloud.serve().await;
    let root = shared.sign_in("root").await;
    let project = root.get("/api/v1/projects").await.json()["data"][0]["id"].clone();
    let mut paths = Vec::new();
    let mut links = Vec::new();
    for name in ["loke", "thor"] {
        links.push(Socket::open(address, "links", name).await.unwrap());
        root.wait_for_device(name, true).await;
        let new = json!({"device": name, "project_id": project});
        let job = root.change(POST, "/api/v1/jobs", &new).await.json();
        paths.push(format!("/api/v1/jobs/{}", job["job_id"].as_str().unwrap()));
    }
    shared
        .cloud
        .run_sql("DELETE FROM devices WHERE name = 'loke'")
        .await;

    shared.cloud.cloud.clean_up().await;

    assert_eq!(root.get(&paths[0]).await.json()["status"], "failed");
    assert_eq!(root.get(&paths[1]).await.json()["status"], "pending");
}

#[tokio::test]
async fn a_name_that_does_not_fit_or_is_taken_is_refused() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let root = shared.sign_in("root").await;
    let long = "a".repeat(65);

    for (name, status) in [
        ("loke", StatusCode::CONFLICT),
        ("", StatusCode::UNPROCESSABLE_ENTITY),
        ("a/b", StatusCode::UNPROCESSABLE_ENTITY),
        ("a.b", StatusCode::UNPROCESSABLE_ENTITY),
        ("links", StatusCode::UNPROCESSABLE_ENTITY),
        (&long, StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let answer = root.change(POST, DEVICES, &json!({"name": name})).await;
        assert_eq!(answer.status, status, "{name:?}: {}", answer.body);
    }
}

#[tokio::test]
async fn only_an_administrator_adds_and_deletes_devices() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let ada = shared.sign_in("ada").await;

    for (method, path) in [
        (POST, DEVICES.to_owned()),
        (POST, format!("{LOKE}/token")),
        (Method::DELETE, LOKE.to_owned()),
    ] {
        let answer = ada.change(method, &path, &json!({"name": "thor"})).await;
        assert_eq!(answer.status, StatusCode::FORBIDDEN, "{path}");
    }
}
