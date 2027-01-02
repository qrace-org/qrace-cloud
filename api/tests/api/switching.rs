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

//! Turning the encryption of a project on and off, with files and jobs in it.

use std::time::Duration;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::utils::browser::{Browser, SharedCloud};
use crate::utils::cloud::{Answer, TestCloud};
use crate::utils::encryption::{confirm_member, set_encryption, sign_in};
use crate::utils::files::Folder;
use crate::utils::lab::{JOBS, Lab, Ticket, get_project, give_token, make_data, write_file};
use crate::utils::runner::Socket;

const POST: Method = Method::POST;
const PUT: Method = Method::PUT;
const PATIENCE: Duration = Duration::from_secs(10);
/// A word in all that is in a project, and in nothing else.
const SECRET: &str = "bell";
/// Whatever the database has of files and jobs that may quote them.
const KEPT: [&str; 9] = [
    "SELECT path FROM files",
    "SELECT content FROM files",
    "SELECT change FROM file_changes",
    "SELECT content FROM file_versions",
    "SELECT message FROM file_versions",
    "SELECT subject FROM audit",
    "SELECT circuit_name FROM jobs WHERE circuit_name IS NOT NULL",
    "SELECT result FROM jobs WHERE result IS NOT NULL",
    "SELECT reason FROM jobs WHERE reason IS NOT NULL",
];

/// Asks to turn the encryption of a project on or off.
async fn ask(browser: &Browser<'_>, id: &str, is_encrypted: bool) -> Answer {
    let path = format!("/api/v1/projects/{id}/encryption");
    let change = json!({"is_encrypted": is_encrypted});
    browser.change(PUT, &path, &change).await
}

/// Counts where the word is stored: in the texts of the database, and in the files of the jobs.
async fn count_secrets(cloud: &TestCloud) -> usize {
    let mut stored = cloud.read_files("jobs");
    let texts = cloud.read_texts(&KEPT).await;
    stored.extend(texts.into_iter().map(String::into_bytes));
    let has_secret = |text: &&Vec<u8>| {
        let mut parts = text.windows(SECRET.len());
        parts.any(|part| part == SECRET.as_bytes())
    };
    stored.iter().filter(has_secret).count()
}

/// Has a job run that is in the clear, and its file fetched.
async fn run_job(lab: &mut Lab, link: &mut Socket) -> Ticket {
    let job = lab.deliver_job(link).await;
    let result = json!({"result": {"memory": [["0x1"]], "note": SECRET}});
    lab.tell(&job, "successful", result).await;
    let (whole, ()) = tokio::join!(
        async { lab.download(&job).await.bytes().await.unwrap() },
        async {
            give_token(link).await;
            let asked = link.read_request().await;
            link.answer(&asked, 200, &make_data()).await;
        }
    );
    assert!(whole == make_data());
    job
}

/// Waits until a project has nothing in the clear any more, or still has.
async fn wait_for_copies(browser: &Browser<'_>, id: &str, are_there: bool) {
    let path = format!("/api/v1/projects/{id}");
    while browser.get(&path).await.json()["has_clear_copies"] != are_there {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Waits until nothing in the clear is left in the cloud, whatever the devices have.
async fn wait_until_sealed(cloud: &TestCloud) {
    while count_secrets(cloud).await != 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

fn read_id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn the_files_of_a_project_are_encrypted_with_it_and_come_back() {
    let shared = SharedCloud::start().await;
    let ada = sign_in(&shared, "ada").await;
    let id = read_id(&get_project(&ada).await);
    let files = Folder::open(&ada).await;
    let file = files.add_file("bell.qasm", "// bell").await;
    let gone = files.add_file("bell-2.qasm", "// bell").await;
    files.ask(Method::DELETE, &gone, json!({})).await;
    let version = json!({"message": "a bell"});
    let versions = format!("{file}/versions");
    let made = files.ask(POST, &versions, version).await;
    assert!(made.status.is_success(), "{}", made.body);
    let read = async || {
        let listed = ada
            .get(&format!("/api/v1/projects/{id}/files{versions}"))
            .await;
        (files.read(&file).await, listed.json())
    };
    let before = read().await;
    let in_the_clear = count_secrets(&shared.cloud).await;

    set_encryption(&ada, &id, true).await;
    let sealed = count_secrets(&shared.cloud).await;
    let encrypted = read().await;
    let later = shared.sign_in("ada").await;
    let locked = later.get(&format!("/api/v1/projects/{id}/files")).await;
    set_encryption(&ada, &id, false).await;

    assert!(in_the_clear >= 5, "{in_the_clear}");
    assert_eq!(sealed, 0);
    assert_eq!(encrypted, before);
    assert_eq!(locked.status, StatusCode::LOCKED, "{}", locked.body);
    assert_eq!(read().await, before);
    // The paths of deleted files do not come back.
    assert_eq!(count_secrets(&shared.cloud).await, in_the_clear - 1);
}

#[tokio::test]
async fn jobs_from_before_are_encrypted_and_deleted_at_their_device() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = run_job(&mut lab, &mut link).await;
    let ada = sign_in(&lab.shared, "ada").await;
    let id = read_id(&get_project(&ada).await);
    let path = format!("{JOBS}/{}", job.id);
    let before = ada.get(&path).await.json();

    set_encryption(&ada, &id, true).await;
    let asked = link.read_request().await;
    wait_for_copies(&ada, &id, true).await;
    link.answer(&asked, 200, b"{}").await;
    wait_for_copies(&ada, &id, false).await;
    let sealed = count_secrets(&lab.shared.cloud).await;
    let shown = ada.get(&path).await.json();
    let circuits = ada.get(&format!("{path}/circuits")).await;
    let measured = ada.get(&format!("{path}/measurements")).await.json();
    let own = lab.download(&job).await;
    let program = lab.shared.cloud.get_with(&lab.token, &path).await.json();

    assert_eq!(asked.what(), format!("DELETE /loke/jobs/{}", job.id));
    assert_eq!(sealed, 0);
    assert_eq!(shown["is_encrypted"], true);
    for field in ["circuit_name", "result", "status", "qpu_seconds"] {
        assert_eq!(shown[field], before[field], "{field}");
    }
    assert_eq!(circuits.body, write_file(&job.id));
    assert_eq!(measured[0]["circuit"], SECRET, "{measured}");
    assert_eq!(own.status().as_u16(), 423);
    assert!(
        own.text()
            .await
            .unwrap()
            .contains("after the job had ended")
    );
    assert_eq!(program["result"], Value::Null, "{program}");

    let token = ada.create_token(Some(&id)).await;
    set_encryption(&ada, &id, false).await;

    assert_eq!(ada.get(&path).await.json(), before);
    assert!(lab.download(&job).await.bytes().await.unwrap() == make_data());
    assert!(link.read_waiting_request().await.is_none());
    let new = json!({"device": "loke"});
    let created = lab.shared.cloud.send_with(&token, POST, JOBS, &new).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
}

#[tokio::test]
async fn jobs_of_a_project_that_is_encrypted_for_the_second_time_are_encrypted_too() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    run_job(&mut lab, &mut link).await;
    lab.close_link(link).await;
    let cloud = &lab.shared.cloud;
    let ada = sign_in(&lab.shared, "ada").await;
    let id = read_id(&get_project(&ada).await);
    set_encryption(&ada, &id, true).await;
    wait_until_sealed(cloud).await;
    set_encryption(&ada, &id, false).await;
    assert!(count_secrets(cloud).await > 0);

    set_encryption(&ada, &id, true).await;

    let sealed = tokio::time::timeout(PATIENCE, wait_until_sealed(cloud)).await;
    assert!(sealed.is_ok(), "a job is still in the clear");
}

#[tokio::test]
async fn a_device_that_is_offline_deletes_what_it_has_once_it_is_back() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = run_job(&mut lab, &mut link).await;
    lab.close_link(link).await;
    let ada = sign_in(&lab.shared, "ada").await;
    let id = read_id(&get_project(&ada).await);

    set_encryption(&ada, &id, true).await;
    wait_until_sealed(&lab.shared.cloud).await;
    let waiting = ada.get(&format!("/api/v1/projects/{id}/encryption")).await;
    let mut link = lab.open_link().await;
    let asked = link.read_request().await;
    wait_for_copies(&ada, &id, true).await;
    // It has deleted the job long ago.
    link.answer(&asked, 404, b"{}").await;
    wait_for_copies(&ada, &id, false).await;
    let done = ada.get(&format!("/api/v1/projects/{id}/encryption")).await;

    assert_eq!(asked.what(), format!("DELETE /loke/jobs/{}", job.id));
    assert_eq!(waiting.json()["devices_with_copies"], json!(["loke"]));
    assert_eq!(done.json()["devices_with_copies"], json!([]));
}

#[tokio::test]
async fn a_project_whose_jobs_are_under_way_stays_as_it_is() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let ada = sign_in(&lab.shared, "ada").await;
    let id = read_id(&get_project(&ada).await);

    let job = lab.create_job().await;
    let awaited = ask(&ada, &id, true).await;
    let cancel = format!("{JOBS}/{}/cancel", job.id);
    ada.change(POST, &cancel, &json!({})).await;
    let job = lab.deliver_job(&mut link).await;
    let waits = ask(&ada, &id, true).await;
    let ended = json!({"job_id": job.id, "device": "loke", "status": "successful"});
    lab.events.tell("job_updated", ended).await;
    let remote = ask(&ada, &id, true).await;

    for (refused, why) in [
        (awaited, "waits or runs"),
        (waits, "waits or runs"),
        (remote, "fetched"),
    ] {
        assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
        assert!(refused.body.contains(why), "{}", refused.body);
    }
    assert_eq!(get_project(&ada).await["is_encrypted"], false);
}

#[tokio::test]
async fn jobs_that_could_not_all_be_decrypted_are_encrypted_again() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    run_job(&mut lab, &mut link).await;
    let broken = run_job(&mut lab, &mut link).await;
    lab.close_link(link).await;
    let cloud = &lab.shared.cloud;
    let ada = sign_in(&lab.shared, "ada").await;
    let id = read_id(&get_project(&ada).await);
    set_encryption(&ada, &id, true).await;
    wait_until_sealed(cloud).await;
    cloud.write(&format!("jobs/data/{}.npz.sealed", broken.id), "spoiled");

    let refused = ask(&ada, &id, false).await;
    let after = count_secrets(cloud).await;
    ada.get(JOBS).await;
    wait_until_sealed(cloud).await;

    assert_eq!(refused.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(after > 0);
    assert_eq!(get_project(&ada).await["is_encrypted"], true);
}

#[tokio::test]
async fn only_the_owner_with_open_keys_encrypts_a_project_and_the_members_hear_of_it() {
    let shared = SharedCloud::start().await;
    let (ada, bob, root) = (
        shared.sign_in("ada").await,
        sign_in(&shared, "bob").await,
        shared.sign_in("root").await,
    );
    let new = json!({"name": "Qubits", "owner_email": "ada@example.com", "qpu_seconds": 60});
    let id = read_id(&root.change(POST, "/api/v1/projects", &new).await.json());
    let members = format!("/api/v1/projects/{id}/members");
    let email = json!({"email": "bob@example.com"});
    ada.change(POST, &members, &email).await;

    let without = ask(&ada, &id, true).await;
    let ada = sign_in(&shared, "ada").await;
    let of_bob = ask(&bob, &id, true).await;
    let of_root = ask(&root, &id, true).await;
    set_encryption(&ada, &id, true).await;
    let twice = ask(&ada, &id, true).await;
    let files = format!("/api/v1/projects/{id}/files");
    let unconfirmed = bob.get(&files).await;
    confirm_member(&id, &ada, &bob).await;
    let confirmed = bob.get(&files).await;
    set_encryption(&ada, &id, false).await;
    let notices = bob.get("/api/v1/notices").await.json();

    assert_eq!(without.status, StatusCode::LOCKED, "{}", without.body);
    assert_eq!(of_bob.status, StatusCode::FORBIDDEN, "{}", of_bob.body);
    assert_eq!(of_root.status, StatusCode::FORBIDDEN, "{}", of_root.body);
    assert_eq!(twice.status, StatusCode::CONFLICT, "{}", twice.body);
    assert_eq!(unconfirmed.status, StatusCode::LOCKED);
    assert_eq!(confirmed.status, StatusCode::OK, "{}", confirmed.body);
    let titles: Vec<&Value> = notices["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| &n["title"])
        .collect();
    assert_eq!(
        titles[..2],
        ["Qubits is no longer encrypted", "Qubits is encrypted"]
    );
}

#[tokio::test]
async fn jobs_of_a_project_that_goes_before_they_are_encrypted_are_emptied() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    run_job(&mut lab, &mut link).await;
    lab.close_link(link).await;
    let ada = sign_in(&lab.shared, "ada").await;
    let id = read_id(&get_project(&ada).await);
    let cloud = &lab.shared.cloud;
    // As if the cloud had stopped before it came to the job.
    let note =
        "INSERT INTO clear_copies (job_id, project_id, device) SELECT id, 'gone', '' FROM jobs";
    cloud.run_sql(note).await;
    let leave = "UPDATE jobs SET project_id = NULL";
    cloud.run_sql(leave).await;
    let fail = "UPDATE jobs SET status = 'failed', reason = 'no gate bell'";
    cloud.run_sql(fail).await;

    cloud.cloud.clean_up().await;

    assert_eq!(count_secrets(cloud).await, 0);
    let copies = cloud.read_texts(&["SELECT job_id FROM clear_copies"]).await;
    assert!(copies.is_empty());
    assert_eq!(get_project(&ada).await["id"], id);
}

#[tokio::test]
async fn a_project_that_is_to_be_encrypted_takes_nothing_before_its_owner_has_opened_it() {
    let shared = SharedCloud::start().await;
    let (ada, bob) = (shared.sign_in("ada").await, sign_in(&shared, "bob").await);
    let root = shared.sign_in("root").await;
    let wish = json!({
        "kind": "new-project", "name": "Qubits", "qpu_seconds": 1.0, "is_encrypted": true,
    });
    let asked = json!({"wish": wish, "reason": "Please."});
    let asked = ada.change(POST, "/api/v1/requests", &asked).await.json();
    let decision = format!("/api/v1/requests/{}/decision", read_id(&asked));
    let granting = json!({"is_granted": true});
    let granted = root.change(POST, &decision, &granting);
    assert_eq!(granted.await.status, StatusCode::OK);
    let projects = ada.get("/api/v1/projects").await.json();
    let mut projects = projects["data"].as_array().unwrap().iter();
    let project = projects
        .find(|project| project["name"] == "Qubits")
        .unwrap();
    let id = read_id(project);
    let members = format!("/api/v1/projects/{id}/members");
    let email = json!({"email": "bob@example.com"});
    ada.change(POST, &members, &email).await;

    let of_ada = Folder::open_of(&ada, &id).add("bell.qasm", "// bell").await;
    let of_bob = Folder::open_of(&bob, &id).add("bell.qasm", "// bell").await;
    let token = json!({"title": "Laptop", "project_id": id, "days": 1});
    let token = bob.change(POST, "/api/v1/tokens", &token).await;
    let ada = sign_in(&shared, "ada").await;
    Folder::open_of(&ada, &id)
        .add_file("bell.qasm", "// bell")
        .await;
    confirm_member(&id, &ada, &bob).await;

    assert_eq!(project["is_encrypted"], true);
    for (refused, why) in [
        (of_ada, "set a passphrase"),
        (of_bob, "its owner has to open it"),
        (token, "its owner has to open it"),
    ] {
        assert_eq!(refused.status, StatusCode::LOCKED, "{}", refused.body);
        assert!(refused.body.contains(why), "{}", refused.body);
    }
    assert_eq!(count_secrets(&shared.cloud).await, 0);
    assert_eq!(Folder::open_of(&bob, &id).list_paths().await, ["bell.qasm"]);
}

#[tokio::test]
async fn an_administrator_has_only_a_project_of_their_own_encrypted_from_its_start() {
    let shared = SharedCloud::start().await;
    shared.sign_in("ada").await;
    let root = sign_in(&shared, "root").await;
    let create = async |owner: &str| {
        let new = json!({"name": "Qubits", "owner_email": owner, "is_encrypted": true});
        root.change(POST, "/api/v1/projects", &new).await
    };

    let refused = create("ada@example.com").await;
    let own = create("root@example.com").await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
    assert_eq!(own.status, StatusCode::CREATED, "{}", own.body);
    assert_eq!(own.json()["is_encrypted"], true);
    let folder = format!("/api/v1/projects/{}/files", read_id(&own.json()));
    assert_eq!(root.get(&folder).await.status, StatusCode::OK);
}
