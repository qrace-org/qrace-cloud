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

//! The passphrase of a user.

use std::collections::BTreeSet;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::utils::browser::{Browser, SharedCloud};

const PASSPHRASE: &str = "correct horse battery";
const OTHER: &str = "staple battery horse";
const PATH: &str = "/api/v1/me/passphrase";

async fn ask(browser: &Browser<'_>, method: Method, rest: &str, body: Value) -> (u16, Value) {
    let path = format!("{PATH}{rest}");
    let answer = browser.change(method, &path, &body).await;
    let body = serde_json::from_str(&answer.body).unwrap_or_default();
    (answer.status.as_u16(), body)
}

#[tokio::test]
async fn one_sets_a_passphrase_loses_it_and_comes_back_with_the_recovery_code() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let none = ada.get(PATH).await.json();
    let (status, set) = ask(&ada, Method::POST, "", json!({"passphrase": PASSPHRASE})).await;
    assert_eq!(status, 201, "{set}");
    let later = shared.sign_in("ada").await;
    let locked = later.get(PATH).await.json();

    let guess = json!({"passphrase": OTHER});
    let (refused, _) = ask(&later, Method::POST, "/unlock", guess).await;
    let recovery = json!({"recovery_code": set["recovery_code"], "passphrase": OTHER});
    let (recovered, next) = ask(&later, Method::POST, "/recovery", recovery).await;

    assert_eq!(none, json!({"is_set": false, "is_unlocked": false}));
    assert_eq!(locked, json!({"is_set": true, "is_unlocked": false}));
    assert_eq!((refused, recovered), (403, 200), "{next}");
    assert_ne!(next["recovery_code"], set["recovery_code"]);
    let unlocked = later.get(PATH).await.json();
    assert_eq!(unlocked, json!({"is_set": true, "is_unlocked": true}));
    // The first browser asks for the new one.
    assert_eq!(ada.get(PATH).await.json(), locked);
    let (status, _) = ask(&ada, Method::POST, "/unlock", json!({"passphrase": OTHER})).await;
    assert_eq!(status, 204);
}

#[tokio::test]
async fn one_changes_and_deletes_ones_passphrase() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let given = json!({"passphrase": PASSPHRASE});
    let (_, set) = ask(&ada, Method::POST, "", given.clone()).await;

    let change = json!({"current": PASSPHRASE, "passphrase": OTHER});
    let (changed, _) = ask(&ada, Method::PUT, "", change).await;
    let (refused, _) = ask(&ada, Method::POST, "/recovery-code", given.clone()).await;
    let other = json!({"passphrase": OTHER});
    let (renewed, next) = ask(&ada, Method::POST, "/recovery-code", other).await;
    let (deleted, _) = ask(&ada, Method::DELETE, "", json!({})).await;
    let (missing, _) = ask(&ada, Method::POST, "/unlock", given).await;

    assert_eq!((changed, refused, renewed), (204, 403, 200));
    assert_ne!(next["recovery_code"], set["recovery_code"]);
    assert_eq!((deleted, missing), (204, 404));
    let none = json!({"is_set": false, "is_unlocked": false});
    assert_eq!(ada.get(PATH).await.json(), none);
}

#[tokio::test]
async fn a_program_has_nothing_to_do_with_a_passphrase() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let token = ada.create_token(None).await;
    let body = json!({
        "passphrase": PASSPHRASE, "current": PASSPHRASE, "recovery_code": "0000",
    });

    for (method, rest) in [
        (Method::GET, ""),
        (Method::POST, ""),
        (Method::PUT, ""),
        (Method::DELETE, ""),
        (Method::POST, "/unlock"),
        (Method::POST, "/recovery"),
        (Method::POST, "/recovery-code"),
    ] {
        let path = format!("{PATH}{rest}");
        let answer = shared.cloud.send_with(&token, method, &path, &body).await;
        assert_eq!(answer.status, StatusCode::FORBIDDEN, "{path}");
    }
}

#[tokio::test]
async fn a_user_has_one_passphrase_looked_at_at_a_time() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let given = json!({"passphrase": PASSPHRASE});
    for user in [&ada, &eve] {
        ask(user, Method::POST, "", given.clone()).await;
    }

    let unlock = |user| ask(user, Method::POST, "/unlock", given.clone());
    let mut refused = 0;
    // Nothing makes the two meet, so they try again until they do.
    for _ in 0..50 {
        let (first, second, other) = tokio::join!(unlock(&ada), unlock(&ada), unlock(&eve));
        let statuses = BTreeSet::from([first.0, second.0]);
        assert!(statuses.contains(&204) && statuses.is_subset(&[204, 429].into()));
        assert_eq!(other.0, 204);
        refused = statuses.len() - 1;
        if refused > 0 {
            break;
        }
    }

    assert_eq!(refused, 1);
    assert_eq!(unlock(&ada).await.0, 204);
}

#[tokio::test]
async fn ones_data_say_when_one_chose_a_passphrase_and_nothing_that_opens_a_thing() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let before = ada.get("/api/v1/me/data").await.json();
    ask(&ada, Method::POST, "", json!({"passphrase": PASSPHRASE})).await;

    let data = ada.get("/api/v1/me/data").await;

    assert_eq!(before["passphrase_set_at"], Value::Null);
    assert!(data.json()["passphrase_set_at"].is_string());
    assert!(!data.body.contains("sealed"), "{}", data.body);
    assert!(data.body.contains("set-passphrase"), "{}", data.body);
}
