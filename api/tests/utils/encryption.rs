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

//! Projects that are encrypted, and the browsers of their members.

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::browser::{Browser, SharedCloud};

/// The passphrase of everyone here.
pub const PASSPHRASE: &str = "correct horse battery";

/// Signs in somebody, who sets a passphrase.
pub async fn sign_in<'a>(shared: &'a SharedCloud, name: &str) -> Browser<'a> {
    let browser = shared.sign_in(name).await;
    let passphrase = json!({"passphrase": PASSPHRASE});
    let set = browser
        .change(Method::POST, "/api/v1/me/passphrase", &passphrase)
        .await;
    assert_eq!(set.status, StatusCode::CREATED, "{}", set.body);
    browser
}

/// Has Ada own an encrypted project, and gives its id.
pub async fn create_project(shared: &SharedCloud, ada: &Browser<'_>) -> String {
    let root = shared.sign_in("root").await;
    let new = json!({"name": "Qubits", "owner_email": "ada@example.com", "qpu_seconds": 60});
    let project = root.change(Method::POST, "/api/v1/projects", &new).await;
    let id = project.json()["id"].as_str().unwrap().to_owned();
    set_encryption(ada, &id, true).await;
    id
}

/// Has the owner of a project turn its encryption on or off.
pub async fn set_encryption(owner: &Browser<'_>, id: &str, is_encrypted: bool) {
    let path = format!("/api/v1/projects/{id}/encryption");
    let change = json!({"is_encrypted": is_encrypted});
    let changed = owner.change(Method::PUT, &path, &change).await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT, "{}", changed.body);
}

/// Lets somebody into a project, and compares the codes of their key and of the project's. Gives their id.
pub async fn add_member(id: &str, ada: &Browser<'_>, name: &str, member: &Browser<'_>) -> String {
    let path = format!("/api/v1/projects/{id}");
    let email = json!({"email": format!("{name}@example.com")});
    ada.change(Method::POST, &format!("{path}/members"), &email)
        .await;
    confirm_member(id, ada, member).await
}

/// Has somebody who can open a project confirm the only member who waits, and that one take the key. Gives their id.
pub async fn confirm_member(id: &str, opener: &Browser<'_>, member: &Browser<'_>) -> String {
    let encryption = format!("/api/v1/projects/{id}/encryption");
    let own = member.get(&encryption).await.json();
    let seen = opener.get(&encryption).await.json();
    assert_eq!(own["obstacle"], "unconfirmed", "{own}");
    assert_eq!(own["own_code"], seen["waiting"][0]["code"]);
    let user_id = seen["waiting"][0]["user_id"].as_str().unwrap().to_owned();
    let confirm = format!("{encryption}/members/{user_id}");
    let code = json!({"code": own["own_code"]});
    let confirmed = opener.change(Method::PUT, &confirm, &code).await;
    assert_eq!(confirmed.status, 204, "{}", confirmed.body);
    let given = member.get(&encryption).await.json();
    assert_eq!(given["obstacle"], "unaccepted", "{given}");
    assert_eq!(given["project_code"], seen["project_code"]);
    let code = json!({"code": given["project_code"]});
    let accept = format!("{encryption}/key");
    let accepted = member.change(Method::PUT, &accept, &code).await;
    assert_eq!(accepted.status, 204, "{}", accepted.body);
    user_id
}
