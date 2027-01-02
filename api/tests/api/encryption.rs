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

//! Encrypted projects.

use axum::http::{Method, StatusCode};
use futures_util::StreamExt;
use serde_json::json;

use crate::utils::browser::{Browser, MAIL, SharedCloud, read_change, watch};
use crate::utils::encryption::{
    PASSPHRASE, add_member, confirm_member, create_project, set_encryption, sign_in,
};
use crate::utils::files::{Folder, write_change};
use crate::utils::lab::get_project;

/// A word in all that the members write, and in nothing else.
const SECRET: &str = "bartimaeus";
const PASSPHRASE_PATH: &str = "/api/v1/me/passphrase";
/// Whatever the database has of files, and of what was done with them.
const KEPT: [&str; 7] = [
    "SELECT path FROM files",
    "SELECT content FROM files",
    "SELECT change FROM file_changes",
    "SELECT content FROM file_versions",
    "SELECT message FROM file_versions",
    "SELECT subject FROM audit",
    "SELECT body FROM notices",
];

/// Whatever the database has of the keys of users.
const KEYS: [&str; 10] = [
    "SELECT public_key FROM user_keys",
    "SELECT sealed_by_passphrase FROM user_keys",
    "SELECT sealed_by_recovery_code FROM user_keys",
    "SELECT sealed_key FROM sessions WHERE sealed_key IS NOT NULL",
    "SELECT public_key FROM tokens WHERE public_key IS NOT NULL",
    "SELECT sealed_key FROM tokens WHERE sealed_key IS NOT NULL",
    "SELECT given_key FROM tokens WHERE given_key IS NOT NULL",
    "SELECT known_key FROM tokens WHERE known_key IS NOT NULL",
    "SELECT sealed_key FROM project_members WHERE sealed_key IS NOT NULL",
    "SELECT known_key FROM project_members WHERE known_key IS NOT NULL",
];

#[tokio::test]
async fn two_members_write_together_in_an_encrypted_file() {
    let shared = SharedCloud::start().await;
    let (ada, eve) = (sign_in(&shared, "ada").await, sign_in(&shared, "eve").await);
    let id = create_project(&shared, &ada).await;
    add_member(&id, &ada, "eve", &eve).await;
    let (of_ada, of_eve) = (Folder::open_of(&ada, &id), Folder::open_of(&eve, &id));
    let name = format!("{SECRET}/b.qasm");
    let content = format!("// {SECRET}");

    let file = of_ada.add_file(&name, &content).await;
    let changes = format!("{file}/changes");
    let change = write_change("ada's page", 0, &json!([[0, "h"], 13]));
    let written = of_ada.ask(Method::POST, &changes, change).await;
    assert_eq!(written.status, 200, "{}", written.body);
    let change = write_change("eve's page", 0, &json!([13, [0, SECRET]]));
    let late = of_eve.ask(Method::POST, &changes, change).await;
    let missed = of_eve.read(&format!("{changes}?since=0")).await;
    let change = write_change("eve's page", 1, &json!([14, [0, SECRET]]));
    let written = of_eve.ask(Method::POST, &changes, change).await;
    let message = json!({"message": SECRET});
    let versions = format!("{file}/versions");
    of_eve.ask(Method::POST, &versions, message).await;

    assert_eq!(late.status, StatusCode::CONFLICT);
    assert_eq!(missed[0]["change"], json!([[0, "h"], 13]));
    assert_eq!(written.status, 200, "{}", written.body);
    let text = format!("h{content}{SECRET}");
    assert_eq!(of_ada.read(&file).await["content"], text);
    assert_eq!(of_ada.list_paths().await, [name]);
    let kept = of_ada.read(&versions).await;
    assert_eq!(kept["data"][0]["message"], SECRET, "{kept}");
    let stored = shared.cloud.read_texts(&KEPT).await;
    assert!(stored.len() >= 6, "{stored:?}");
    assert!(
        stored.iter().all(|text| !text.contains(SECRET)),
        "{stored:?}"
    );
}

#[tokio::test]
async fn paths_in_an_encrypted_project_are_in_order_and_taken_once() {
    let shared = SharedCloud::start().await;
    let ada = sign_in(&shared, "ada").await;
    let id = create_project(&shared, &ada).await;
    let folder = Folder::open_of(&ada, &id);
    let c = folder.add_file("c.qasm", "").await;
    folder.add_file(&format!("{SECRET}/a.qasm"), "").await;
    folder.add_file("b.qasm", "").await;
    folder.add_file("x/a.qasm", "").await;

    let again = folder.add("b.qasm", "").await;
    let taken = folder.ask(Method::PATCH, &c, json!({"path": "b.qasm"}));
    let taken = taken.await;
    let onto = json!({"folder": "x", "path": SECRET});
    let onto = folder.ask(Method::PATCH, "", onto).await;
    let own = folder.ask(Method::PATCH, &c, json!({"path": "c.qasm"}));
    let own = own.await;

    for refused in [again, taken, onto] {
        assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
    }
    assert_eq!(own.status, 200, "{}", own.body);
    let first = format!("{SECRET}/a.qasm");
    let paths = ["b.qasm", &first, "c.qasm", "x/a.qasm"];
    assert_eq!(folder.list_paths().await, paths);
    let moved = json!({"folder": "x", "path": "x/y"});
    let inside = folder.ask(Method::PATCH, "", moved).await;
    assert_eq!(inside.status, StatusCode::CONFLICT);
    let deleted = format!("?folder={SECRET}");
    let deleted = folder.ask(Method::DELETE, &deleted, json!({})).await;
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    let audit = shared
        .cloud
        .read_texts(&["SELECT subject FROM audit WHERE action = 'delete-folder'"])
        .await;
    assert!(
        audit[0].starts_with(&id) && audit[0].len() == 73,
        "{audit:?}"
    );
}

#[tokio::test]
async fn who_has_left_an_encrypted_project_opens_nothing_new() {
    let shared = SharedCloud::start().await;
    let (ada, eve) = (sign_in(&shared, "ada").await, sign_in(&shared, "eve").await);
    let id = create_project(&shared, &ada).await;
    let eve_id = add_member(&id, &ada, "eve", &eve).await;
    let (of_ada, of_eve) = (Folder::open_of(&ada, &id), Folder::open_of(&eve, &id));
    let old = of_ada.add_file("old.qasm", "h q;").await;
    of_eve.read(&old).await;
    let keys = ["SELECT known_key FROM project_members WHERE known_key IS NOT NULL"];
    let had = shared.cloud.read_texts(&keys).await;

    let member = format!("/api/v1/projects/{id}/members/{eve_id}");
    let left = eve.change(Method::DELETE, &member, &json!({})).await;
    let new = of_ada.add_file("new.qasm", "x q;").await;

    assert_eq!(left.status, 204, "{}", left.body);
    for file in [&old, &new] {
        let path = format!("/api/v1/projects/{id}/files{file}");
        assert_eq!(eve.get(&path).await.status, StatusCode::NOT_FOUND);
    }
    // What is written from now on needs the second key, which was made once she had gone.
    let stored = ["SELECT content FROM files"];
    let stored = shared.cloud.read_texts(&stored).await;
    let after: Vec<_> = stored
        .iter()
        .filter(|text| text.starts_with("2."))
        .collect();
    assert_eq!((stored.len(), after.len()), (2, 1), "{stored:?}");
    let has = shared.cloud.read_texts(&keys).await;
    assert_eq!((had.len(), has.len()), (2, 1));
    assert!(has[0].starts_with("2."), "{has:?}");
    assert_eq!(of_ada.read(&old).await["content"], "h q;");
    assert_eq!(of_ada.read(&new).await["content"], "x q;");
}

#[tokio::test]
async fn an_encrypted_project_is_locked_without_the_passphrase_and_for_programs() {
    let shared = SharedCloud::start().await;
    let ada = sign_in(&shared, "ada").await;
    let id = create_project(&shared, &ada).await;
    let of_ada = Folder::open_of(&ada, &id);
    let file = of_ada.add_file("own.qasm", "").await;
    let token = ada.create_token(None).await;
    let path = format!("/api/v1/projects/{id}/files");

    let later = shared.sign_in("ada").await;
    let locked = later.get(&path).await;
    let refused = Folder::open_of(&later, &id);
    let refused = refused.ask(Method::DELETE, &file, json!({})).await;
    let program = shared.cloud.get_with(&token, &path).await;
    let data = later.get("/api/v1/me/data").await.json();
    let unlock = json!({"passphrase": "correct horse battery"});
    later
        .change(Method::POST, "/api/v1/me/passphrase/unlock", &unlock)
        .await;

    for answer in [&locked, &refused, &program] {
        assert_eq!(answer.status, StatusCode::LOCKED, "{}", answer.body);
    }
    assert!(program.body.contains("browser only"), "{}", program.body);
    let reason = "the project is encrypted: give your passphrase in this browser";
    let missing = json!([{"project_id": id, "reason": reason}]);
    assert_eq!(data["locked_projects"], missing);
    let of_program = shared.cloud.get_with(&token, "/api/v1/me/data").await;
    let reason = &of_program.json()["locked_projects"][0]["reason"];
    assert!(reason.as_str().unwrap().contains("browser only"));
    assert_eq!(data["files"], json!([]));
    assert_eq!(later.get(&path).await.status, StatusCode::OK);
    let data = later.get("/api/v1/me/data").await.json();
    assert_eq!(data["files"][0]["path"], "own.qasm");
    assert_eq!(data["locked_projects"], json!([]));
}

#[tokio::test]
async fn a_token_for_an_encrypted_project_takes_a_browser_that_opens_it() {
    let shared = SharedCloud::start().await;
    let ada = sign_in(&shared, "ada").await;
    let id = create_project(&shared, &ada).await;
    let new = json!({"title": "laptop", "project_id": id, "days": 1});

    let later = shared.sign_in("ada").await;
    let locked = later.change(Method::POST, "/api/v1/tokens", &new).await;
    let made = ada.change(Method::POST, "/api/v1/tokens", &new).await;

    assert_eq!(locked.status, StatusCode::LOCKED, "{}", locked.body);
    assert!(locked.body.contains("passphrase"), "{}", locked.body);
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
}

#[tokio::test]
async fn members_who_look_are_told_when_somebody_has_other_keys_or_is_locked() {
    let shared = SharedCloud::start().await;
    let (ada, eve) = (sign_in(&shared, "ada").await, sign_in(&shared, "eve").await);
    let id = create_project(&shared, &ada).await;
    add_member(&id, &ada, "eve", &eve).await;
    let address = shared.cloud.serve().await;
    let mut events = watch(address, &ada.cookie).await.bytes_stream();

    let path = "/api/v1/me/passphrase";
    let (old, new) = ("correct horse battery", "another horse battery");
    let change = json!({"current": old, "passphrase": new});
    let set = json!({"passphrase": old});
    for (method, body) in [
        (Method::PUT, change),
        (Method::DELETE, json!({})),
        (Method::POST, set),
    ] {
        let answer = eve.change(method, path, &body).await;
        assert!(answer.status.is_success(), "{}", answer.body);
        let told = read_change(&events.next().await.unwrap().unwrap());
        assert_eq!(told["kind"], "project", "{told}");
    }
    let encryption = format!("/api/v1/projects/{id}/encryption");
    let seen = ada.get(&encryption).await.json();
    assert!(seen["waiting"][0]["code"].is_string(), "{seen}");
}

#[tokio::test]
async fn ones_data_have_what_one_wrote_in_an_encrypted_project_and_name_what_does_not_open() {
    let shared = SharedCloud::start().await;
    let (ada, eve) = (sign_in(&shared, "ada").await, sign_in(&shared, "eve").await);
    let id = create_project(&shared, &ada).await;
    add_member(&id, &ada, "eve", &eve).await;
    let (of_ada, of_eve) = (Folder::open_of(&ada, &id), Folder::open_of(&eve, &id));
    of_ada.add_file("ada.qasm", "h q;").await;
    let file = of_eve.add_file("eve.qasm", "x q;").await;
    let versions = format!("{file}/versions");
    let message = json!({"message": SECRET});
    of_eve.ask(Method::POST, &versions, message).await;

    let data = eve.get("/api/v1/me/data").await.json();

    assert_eq!(data["files"].as_array().unwrap().len(), 1, "{data}");
    assert_eq!(data["files"][0]["path"], "eve.qasm");
    assert_eq!(data["files"][0]["content"], "x q;");
    assert_eq!(data["file_versions"][0]["message"], SECRET);
    assert_eq!(data["locked_projects"], json!([]));
    shared.cloud.run_sql("UPDATE files SET content = ''").await;
    let data = eve.get("/api/v1/me/data").await;
    assert_eq!(data.status, StatusCode::OK, "{}", data.body);
    let missing = &data.json()["locked_projects"][0];
    assert_eq!(missing["project_id"], json!(id));
    let reason = missing["reason"].as_str().unwrap();
    assert!(reason.contains("cannot be decrypted"), "{reason}");
}

#[tokio::test]
async fn who_deletes_themselves_or_is_deleted_leaves_no_key_and_the_others_open_all() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = sign_in(&shared, "ada").await;
    let id = create_project(&shared, &ada).await;
    let of_ada = Folder::open_of(&ada, &id);
    for is_by_administrator in [false, true] {
        let before = shared.cloud.read_texts(&KEYS).await;
        let eve = sign_in(&shared, "eve").await;
        let eve_id = add_member(&id, &ada, "eve", &eve).await;
        eve.create_token(Some(&id)).await;
        let old = Folder::open_of(&eve, &id);
        let old = old.add_file("eve.qasm", "x q;").await;
        let mut own = shared.cloud.read_texts(&KEYS).await;
        own.retain(|key| !before.contains(key));
        // The pair with its two encryptions, its copy in the browser, the pair of the token, and the notes that both have of the
        // project's key.
        assert_eq!(own.len(), 8, "{own:?}");

        // Whoever has lost the passphrase has only a browser that is locked.
        let later = shared.sign_in("eve").await;
        let (browser, path) = if is_by_administrator {
            (&root, format!("/api/v1/users/{eve_id}"))
        } else {
            (&later, "/api/v1/me".to_owned())
        };
        let deleted = browser.change(Method::DELETE, &path, &json!({})).await;

        assert_eq!(deleted.status, 204, "{}", deleted.body);
        let left = shared.cloud.read_texts(&KEYS).await;
        assert!(left.iter().all(|key| !own.contains(key)), "{left:?}");
        assert_eq!(of_ada.read(&old).await["content"], "x q;");
        let new = of_ada.add_file("new.qasm", "h q;").await;
        let path = format!("/api/v1/projects/{id}/files{new}");
        assert_eq!(eve.get(&path).await.status, StatusCode::UNAUTHORIZED);
        let again = shared.sign_in("eve").await;
        assert_eq!(again.get(&path).await.status, StatusCode::NOT_FOUND);
        let generation = if is_by_administrator { "3." } else { "2." };
        let latest = ["SELECT content FROM files ORDER BY created_at DESC"];
        let latest = shared.cloud.read_texts(&latest).await;
        assert!(latest[0].starts_with(generation), "{latest:?}");
        for file in [&old, &new] {
            of_ada.ask(Method::DELETE, file, json!({})).await;
        }
        again.change(Method::DELETE, "/api/v1/me", &json!({})).await;
    }
}

#[tokio::test]
async fn the_last_one_who_can_open_a_project_stays_until_another_is_confirmed() {
    let shared = SharedCloud::start().await;
    let (ada, eve) = (sign_in(&shared, "ada").await, sign_in(&shared, "eve").await);
    let id = create_project(&shared, &ada).await;
    let eve_id = add_member(&id, &ada, "eve", &eve).await;
    let lost = async |who: &Browser<'_>| who.get("/api/v1/me/lost-projects").await.json();
    assert_eq!(lost(&eve).await, json!([]));
    // Ada has forgotten hers, and sets another one.
    ada.change(Method::DELETE, PASSPHRASE_PATH, &json!({}))
        .await;
    let new = json!({"passphrase": "another horse battery"});
    ada.change(Method::POST, PASSPHRASE_PATH, &new).await;
    let member = format!("/api/v1/projects/{id}/members/{eve_id}");

    let refused = [
        eve.change(Method::DELETE, &member, &json!({})).await,
        ada.change(Method::DELETE, &member, &json!({})).await,
    ];
    let named = (lost(&eve).await, lost(&ada).await);
    let (root, user) = (
        shared.sign_in("root").await,
        format!("/api/v1/users/{eve_id}"),
    );
    let disable = json!({"is_active": false});
    root.change(Method::PATCH, &user, &disable).await;
    let while_disabled = ada.change(Method::DELETE, &member, &json!({})).await;
    root.change(Method::PATCH, &user, &json!({"is_active": true}))
        .await;
    let eve = shared.sign_in("eve").await;
    let passphrase = json!({"passphrase": PASSPHRASE});
    let unlock = format!("{PASSPHRASE_PATH}/unlock");
    eve.change(Method::POST, &unlock, &passphrase).await;
    confirm_member(&id, &eve, &ada).await;
    let after = lost(&eve).await;
    let left = eve.change(Method::DELETE, &member, &json!({})).await;

    for answer in refused.into_iter().chain([while_disabled]) {
        assert_eq!(answer.status, StatusCode::CONFLICT, "{}", answer.body);
        assert!(answer.body.contains("confirm another member first"));
    }
    assert_eq!(
        named,
        (
            json!([{"id": id, "name": "Qubits", "has_others": true}]),
            json!([])
        )
    );
    assert_eq!(after, json!([]));
    assert_eq!(left.status, 204, "{}", left.body);
}

#[tokio::test]
async fn of_two_who_leave_at_once_one_stays_who_can_open_the_project_and_may_delete_themselves() {
    let shared = SharedCloud::start().await;
    let ada = sign_in(&shared, "ada").await;
    let (eve, ben) = (sign_in(&shared, "eve").await, sign_in(&shared, "ben").await);
    let id = create_project(&shared, &ada).await;
    let eve_id = add_member(&id, &ada, "eve", &eve).await;
    let ben_id = add_member(&id, &ada, "ben", &ben).await;
    ada.change(Method::DELETE, PASSPHRASE_PATH, &json!({}))
        .await;
    let members = format!("/api/v1/projects/{id}/members");
    let (of_eve, of_ben) = (format!("{members}/{eve_id}"), format!("{members}/{ben_id}"));
    let nothing = json!({});

    let (one, other) = tokio::join!(
        eve.change(Method::DELETE, &of_eve, &nothing),
        ben.change(Method::DELETE, &of_ben, &nothing)
    );
    let last = if one.status == 204 { &ben } else { &eve };
    let deleted = last.change(Method::DELETE, "/api/v1/me", &nothing).await;

    let mut statuses = [one.status.as_u16(), other.status.as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [204, 409]);
    assert_eq!(deleted.status, 204, "{}", deleted.body);
}

#[tokio::test]
async fn the_last_one_who_can_open_a_project_keeps_their_passphrase_until_another_is_confirmed() {
    let shared = SharedCloud::start().await;
    let (ada, eve) = (sign_in(&shared, "ada").await, sign_in(&shared, "eve").await);
    let id = create_project(&shared, &ada).await;
    let own = get_project(&ada).await["id"].as_str().unwrap().to_owned();
    set_encryption(&ada, &own, true).await;
    let nothing = json!({});
    let drop_keys =
        async |who: &Browser<'_>| who.change(Method::DELETE, PASSPHRASE_PATH, &nothing).await;
    let members = format!("/api/v1/projects/{id}/members");
    let email = json!({"email": "eve@example.com"});
    ada.change(Method::POST, &members, &email).await;

    let refused = drop_keys(&ada).await;
    let state = ada.get(PASSPHRASE_PATH).await.json();
    let lost = ada.get("/api/v1/me/lost-projects").await.json();
    confirm_member(&id, &ada, &eve).await;
    let (one, other) = tokio::join!(drop_keys(&ada), drop_keys(&eve));

    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
    let message = "nobody else can open “Qubits”: confirm another member first";
    assert_eq!(refused.json()["detail"], message);
    assert_eq!(state["is_unlocked"], true);
    // Nobody can be confirmed in the personal one, which is therefore no reason to refuse.
    let others: Vec<_> = lost
        .as_array()
        .unwrap()
        .iter()
        .map(|project| (project["id"] == own, &project["has_others"]))
        .collect();
    assert_eq!(others.len(), 2, "{lost}");
    assert!(others.contains(&(true, &json!(false))), "{lost}");
    assert!(others.contains(&(false, &json!(true))), "{lost}");
    let mut statuses = [one.status.as_u16(), other.status.as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [204, 409]);
}

#[tokio::test]
async fn who_deletes_the_last_one_who_can_open_a_project_is_told_so() {
    let shared =
        SharedCloud::start_with(&format!("retention.unused_account_days = 100\n{MAIL}")).await;
    let (ada, eve) = (sign_in(&shared, "ada").await, sign_in(&shared, "eve").await);
    let id = create_project(&shared, &ada).await;
    let eve_id = add_member(&id, &ada, "eve", &eve).await;
    ada.change(Method::DELETE, PASSPHRASE_PATH, &json!({}))
        .await;
    let own = get_project(&eve).await["id"].as_str().unwrap().to_owned();
    set_encryption(&eve, &own, true).await;
    let root = shared.sign_in("root").await;

    let path = format!("/api/v1/users/{eve_id}/lost-projects");
    let for_root = root.get(&path).await.json();
    let leave = "UPDATE users SET last_active_at = 0 WHERE email = 'eve@example.com'";
    shared.cloud.run_sql(leave).await;
    shared.cloud.cloud.clean_up().await;
    let notices = eve.get("/api/v1/notices").await.json();

    let qubits = json!({"id": id, "name": "Qubits", "has_others": true});
    assert_eq!(for_root, json!([qubits]));
    let body = notices["data"][0]["body"].as_str().unwrap();
    assert!(
        body.contains("Nobody else can open “Qubits”: confirm"),
        "{body}"
    );
}

#[tokio::test]
async fn members_who_look_are_told_of_another_key() {
    let shared = SharedCloud::start().await;
    let (ada, eve) = (sign_in(&shared, "ada").await, sign_in(&shared, "eve").await);
    let id = create_project(&shared, &ada).await;
    let eve_id = add_member(&id, &ada, "eve", &eve).await;
    let address = shared.cloud.serve().await;
    let member = format!("/api/v1/projects/{id}/members/{eve_id}");
    eve.change(Method::DELETE, &member, &json!({})).await;
    let mut events = watch(address, &ada.cookie).await.bytes_stream();

    let encryption = format!("/api/v1/projects/{id}/encryption");
    ada.get(&encryption).await;

    let told = read_change(&events.next().await.unwrap().unwrap());
    assert_eq!(told, json!({"kind": "project", "id": id}));
}

#[tokio::test]
async fn a_long_change_to_an_encrypted_file_reaches_the_others() {
    let shared = SharedCloud::start().await;
    let ada = sign_in(&shared, "ada").await;
    let id = create_project(&shared, &ada).await;
    let folder = Folder::open_of(&ada, &id);
    let file = folder.add_file("a.qasm", "").await;
    let text = "x".repeat(900_000);
    let changes = format!("{file}/changes");
    let change = write_change("page", 0, &json!([[0, text]]));

    let sent = folder.ask(Method::POST, &changes, change).await;
    let told = folder.read(&format!("{changes}?since=0")).await;

    assert_eq!(sent.status, 200, "{}", sent.body);
    assert_eq!(told.as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn what_somebody_changes_in_the_database_is_not_taken_for_what_members_wrote() {
    let shared = SharedCloud::start().await;
    let ada = sign_in(&shared, "ada").await;
    let id = create_project(&shared, &ada).await;
    let folder = Folder::open_of(&ada, &id);
    let first = folder.add_file("a.qasm", "h q;").await;
    folder.add_file("b.qasm", "x q;").await;

    let swap = "UPDATE files SET content = (SELECT MAX(content) FROM files), revision = 0";
    shared.cloud.run_sql(swap).await;
    let list = folder.read("").await;
    let ids = list["files"].as_array().unwrap().iter();
    let mut statuses = Vec::new();
    for file in ids {
        let file = format!("/{}", file["id"].as_str().unwrap());
        let path = format!("/api/v1/projects/{id}/files{file}");
        statuses.push(ada.get(&path).await.status.as_u16());
    }
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 500]);
    let plain = "UPDATE files SET content = 'h q;'";
    shared.cloud.run_sql(plain).await;
    let path = format!("/api/v1/projects/{id}/files{first}");
    assert_eq!(ada.get(&path).await.status, 500);
}

#[tokio::test]
async fn a_project_that_is_not_encrypted_has_nobody_to_confirm() {
    let shared = SharedCloud::start().await;
    let ada = sign_in(&shared, "ada").await;
    let projects = ada.get("/api/v1/projects").await.json();
    let id = projects["data"][0]["id"].as_str().unwrap();

    let encryption = ada.get(&format!("/api/v1/projects/{id}/encryption")).await;

    let expected = json!({
        "is_encrypted": false, "waiting": [], "changed_devices": [], "devices_with_copies": [],
    });
    assert_eq!(encryption.json(), expected);
    assert_eq!(projects["data"][0]["is_encrypted"], false);
}
