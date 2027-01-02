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

//! Jobs of encrypted projects, from the program that sends one to the device that runs it, and back.

use axum::http::{Method, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use qrace_cloud::libs::crypto::{JobKey, JobPart};
use serde_json::{Value, json};

use crate::utils::browser::Browser;
use crate::utils::cloud::Answer;
use crate::utils::encryption::{PASSPHRASE, add_member, sign_in};
use crate::utils::lab::{JOBS, Lab, Ticket, answer, give_token, make_data, take_job, write_file};
use crate::utils::runner::{Asked, JobKeys, Socket};

const POST: Method = Method::POST;
const PUT: Method = Method::PUT;
/// A word in all that is in a job, and in nothing else.
const SECRET: &str = "bell";
/// Whatever the database has of jobs that may quote them.
const KEPT: [&str; 4] = [
    "SELECT circuit_name FROM jobs WHERE circuit_name IS NOT NULL",
    "SELECT result FROM jobs WHERE result IS NOT NULL",
    "SELECT reason FROM jobs WHERE reason IS NOT NULL",
    "SELECT sealed_reason FROM jobs WHERE sealed_reason IS NOT NULL",
];
/// Whatever the database has of the keys of jobs.
const KEYS: [&str; 4] = [
    "SELECT sealed_key FROM jobs WHERE sealed_key <> ''",
    "SELECT token_key FROM jobs WHERE token_key <> ''",
    "SELECT sealed_runner FROM jobs WHERE sealed_runner IS NOT NULL",
    "SELECT given_to FROM jobs WHERE given_to IS NOT NULL",
];
/// Another key that a runner is registered with.
const MOVE_DEVICE: &str = concat!(
    "UPDATE devices SET public_key = '",
    include_str!("../fixtures/cloud.pem"),
    "'"
);

/// Creates a job and has the device take it, and gives its key as the runner has it.
async fn deliver(lab: &Lab, link: &mut Socket, keys: &JobKeys) -> (Ticket, JobKey) {
    let job = lab.create_job().await;
    let (uploaded, (_, asked)) = tokio::join!(lab.upload(&job), take_job(link, 200, b"{}"));
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    let key = keys.open(&job.id, &asked.read_form()).unwrap();
    (job, key)
}

/// Has the runner restart, which then has a link and keys anew, and is asked after a job that still waits.
async fn restart(lab: &Lab, link: Socket, job: &Ticket) -> (Socket, JobKeys) {
    lab.close_link(link).await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let update = json!({"job_id": job.id, "status": "pending"});
    answer(&mut link, 200, &update).await;
    (link, keys)
}

/// Signs Ada in once more, and gives her passphrase there.
async fn unlock(lab: &Lab) -> Browser<'_> {
    let browser = lab.shared.sign_in("ada").await;
    let unlock = json!({"passphrase": PASSPHRASE});
    let path = "/api/v1/me/passphrase/unlock";
    let opened = browser.change(POST, path, &unlock).await;
    assert!(opened.status.is_success(), "{}", opened.body);
    browser
}

async fn get_project_id(lab: &Lab) -> String {
    let ada = lab.shared.sign_in("ada").await;
    let projects = ada.get("/api/v1/projects").await.json();
    let mut projects = projects["data"].as_array().unwrap().iter();
    let encrypted = projects.find(|project| project["is_encrypted"] == true);
    encrypted.unwrap()["id"].as_str().unwrap().to_owned()
}

/// Whether anything that is stored of jobs has the word.
async fn is_secret_stored(lab: &Lab) -> bool {
    let mut stored: Vec<Vec<u8>> = lab.shared.cloud.read_files("jobs");
    let texts = lab.shared.cloud.read_texts(&KEPT).await;
    stored.extend(texts.into_iter().map(String::into_bytes));
    let has_secret = |text: &Vec<u8>| {
        let mut parts = text.windows(SECRET.len());
        parts.any(|part| part == SECRET.as_bytes())
    };
    stored.iter().any(has_secret)
}

/// Answers that what the cloud asks next is done, and gives what it was.
async fn finish(link: &mut Socket) -> Asked {
    answer(link, 200, &json!({})).await
}

#[tokio::test]
async fn what_is_in_a_job_of_an_encrypted_project_is_stored_and_sent_encrypted() {
    let mut lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let job = lab.create_job().await;

    let (uploaded, (_, delivered)) =
        tokio::join!(lab.upload(&job), take_job(&mut link, 200, b"{}"));
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    let file = delivered.read_form();
    let key = keys.open(&job.id, &file).unwrap();
    let result = json!({"memory": [["0x1"]], "note": SECRET});
    let sealed = key.seal_text(JobPart::Result, &result.to_string());
    let reply = lab.tell(&job, "successful", json!({"sealed_result": sealed}));
    let reply = reply.await;
    let data = key.seal_file(JobPart::Measurements, &make_data());
    let measurements = format!("{JOBS}/{}/measurements", job.id);
    let (list, ()) = tokio::join!(lab.get(&measurements), async {
        give_token(&mut link).await;
        let asked = link.read_request().await;
        link.answer(&asked, 200, &data).await;
    });
    let signal = format!("{measurements}/circuit0_measurement0");
    let signal = lab.get(&signal).await;
    let whole = lab.download(&job).await.bytes().await.unwrap();
    let circuits = format!("{JOBS}/{}/circuits", job.id);
    let circuits = lab.shared.cloud.get_with(&lab.token, &circuits).await;
    let shown = lab.get_job(&job).await;
    let listed = lab.get(JOBS).await["data"][0].clone();

    let sent = STANDARD.decode(file["sealed_file"].as_str().unwrap());
    let own = key.seal_file(JobPart::Circuits, write_file(&job.id).as_bytes());
    assert_eq!(sent.unwrap().len(), own.len());
    assert_eq!(file["job_id"], job.id);
    assert_eq!(reply["status"], "success", "{reply}");
    assert!(!is_secret_stored(&lab).await);
    assert_eq!(list[0]["circuit"], SECRET, "{list}");
    assert_eq!(signal["i"], json!([0.5, 1.5]));
    assert!(whole == make_data());
    assert_eq!(circuits.body, write_file(&job.id));
    assert_eq!(circuits.headers["content-type"], "application/json");
    assert_eq!(shown["result"], result);
    for seen in [&shown, &listed] {
        assert_eq!(seen["circuit_name"], SECRET, "{seen}");
        assert_eq!(seen["is_encrypted"], true);
        assert_eq!(seen["locked_reason"], Value::Null);
    }
}

#[tokio::test]
async fn a_part_of_an_encrypted_file_is_opened_by_itself_and_while_it_comes() {
    let mut lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let (job, key) = deliver(&lab, &mut link, &keys).await;
    lab.tell(&job, "successful", json!({})).await;
    let letters: String = (0..200_000_u32)
        .map(|place| char::from(b'a' + (place % 23) as u8))
        .collect();
    let sealed = key.seal_file(JobPart::Measurements, letters.as_bytes());

    let (early, ()) = tokio::join!(
        async {
            let mut answer = lab.download(&job).await;
            assert_eq!(answer.content_length(), Some(200_000));
            answer.chunk().await.unwrap().unwrap()
        },
        async {
            give_token(&mut link).await;
            let asked = link.read_request().await;
            link.begin_file(&asked, sealed.len()).await;
            link.send_piece(&asked, &sealed[..70_000]).await;
            // The first piece is there, and is read before the rest comes.
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            link.send_piece(&asked, &sealed[70_000..]).await;
            link.send_piece(&asked, &[]).await;
        }
    );
    let url = format!("http://{}{JOBS}/{}/data", lab.address, job.id);
    let ask = async |range: &str| {
        let request = reqwest::Client::new().get(&url).bearer_auth(&job.token);
        request.header("range", range).send().await.unwrap()
    };
    let whole = lab.download(&job).await.text().await.unwrap();
    // Parts are for a file that is here whole.
    while ask("bytes=0-0").await.status().as_u16() != 206 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    let middle = ask("bytes=65530-131080").await;
    let end = ask("bytes=-5").await;
    let beyond = ask("bytes=200000-").await;

    assert!(letters.as_bytes().starts_with(&early) && !early.is_empty());
    assert!(whole == letters);
    assert_eq!(middle.status().as_u16(), 206);
    let place = middle.headers()["content-range"].clone();
    assert_eq!(place, "bytes 65530-131080/200000");
    assert!(middle.text().await.unwrap() == letters[65_530..=131_080]);
    assert_eq!(end.text().await.unwrap(), letters[199_995..]);
    assert_eq!(beyond.status().as_u16(), 416);
}

#[tokio::test]
async fn a_job_shows_nothing_of_what_is_in_it_to_who_cannot_open_its_project() {
    let mut lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let (job, key) = deliver(&lab, &mut link, &keys).await;
    let reason = key.seal_text(JobPart::Reason, "line 1: bell");
    lab.tell(&job, "failed", json!({"sealed_reason": reason}))
        .await;
    let (later, root) = (
        lab.shared.sign_in("ada").await,
        lab.shared.sign_in("root").await,
    );
    let path = format!("{JOBS}/{}", job.id);

    let own = lab.get_job(&job).await;
    let locked = later.get(&path).await.json();
    let listed = later.get(JOBS).await.json()["data"][0].clone();
    let of_root = root.get(&path).await.json();

    assert_eq!(own["failure_reason"], "line 1: bell");
    let why = "the project is encrypted: give your passphrase in this browser";
    for seen in [locked, listed] {
        assert_eq!(seen["locked_reason"], why, "{seen}");
        assert_eq!(seen["status"], "failed");
        for hidden in ["circuit_name", "failure_reason", "result"] {
            assert_eq!(seen[hidden], Value::Null, "{seen}");
        }
    }
    assert_eq!(of_root["is_encrypted"], true);
    assert_eq!(of_root["failure_reason"], Value::Null);
    for kind in ["circuits", "data", "measurements", "measurements/x"] {
        let refused = later.get(&format!("{path}/{kind}")).await;
        assert_eq!(refused.status, StatusCode::LOCKED, "{}", refused.body);
    }
}

#[tokio::test]
async fn what_a_device_says_of_encrypted_circuits_is_stored_encrypted() {
    let lab = Lab::start_encrypted().await;
    let mut link = lab.open_sealed_link(&JobKeys::make()).await;
    let job = lab.create_job().await;

    let fault = json!({"detail": {"message": "no gate bell", "circuit_index": 0}});
    let fault = fault.to_string();
    let (refused, _) = tokio::join!(lab.upload(&job), take_job(&mut link, 400, fault.as_bytes()));

    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(refused.json()["detail"], "no gate bell");
    let failed = lab.get_job(&job).await;
    assert_eq!(failed["failure_reason"], "no gate bell", "{failed}");
    assert!(!is_secret_stored(&lab).await);
}

#[tokio::test]
async fn a_reason_to_cancel_an_encrypted_job_is_encrypted_for_who_can_open_it() {
    let lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let reason = json!({"reason": "bell was wrong"});
    let cloud = &lab.shared.cloud;
    let (job, key) = deliver(&lab, &mut link, &keys).await;
    let (silent, _) = deliver(&lab, &mut link, &keys).await;
    let (waiting, other) = (lab.create_job().await, lab.create_job().await);
    let root = lab.shared.sign_in("root").await;
    let path = |job: &Ticket| format!("{JOBS}/{}/cancel", job.id);

    let job_path = path(&job);
    let (there, asked) = tokio::join!(
        cloud.send_with(&lab.token, POST, &job_path, &reason),
        finish(&mut link)
    );
    let silent_path = path(&silent);
    let nothing = json!({});
    let (unexplained, told) = tokio::join!(
        cloud.send_with(&lab.token, POST, &silent_path, &nothing),
        finish(&mut link)
    );
    let upload = format!("/api/v1/uploads/{}/cancel", waiting.id);
    let here = cloud.send_with(&waiting.token, POST, &upload, &reason);
    let here = here.await;
    let refused = root.change(POST, &path(&other), &reason).await;
    let without = root.change(POST, &path(&other), &json!({})).await;

    assert_eq!(there.status, StatusCode::OK, "{}", there.body);
    let sealed = asked.json()["sealed_reason"].as_str().unwrap().to_owned();
    let opened = key.open_text(JobPart::Reason, &sealed).unwrap();
    assert_eq!(opened, "bell was wrong");
    assert_eq!(unexplained.status, StatusCode::OK, "{}", unexplained.body);
    // The runner knows this one, which quotes nothing.
    assert_eq!(told.json(), json!({"reason": "cancelled by its user"}));
    assert_eq!(here.status, StatusCode::OK, "{}", here.body);
    let shown = lab.get_job(&waiting).await;
    assert_eq!(shown["cancellation_reason"], "bell was wrong");
    assert_eq!(refused.status, StatusCode::LOCKED, "{}", refused.body);
    assert_eq!(without.status, StatusCode::OK, "{}", without.body);
    let shown = lab.get_job(&other).await;
    let fixed = "cancelled by an administrator";
    assert_eq!(shown["cancellation_reason"], fixed);
    assert!(!is_secret_stored(&lab).await);
}

#[tokio::test]
async fn a_runner_that_tells_no_key_gets_no_encrypted_job_and_no_circuits_to_check() {
    let lab = Lab::start_encrypted().await;
    let mut link = lab.open_link().await;

    let refused = lab.ask_for_job().await;
    let params = json!({"params": {"circuits": [], "shots": 1}});
    let unchecked = lab.check(&lab.token, &params).await;

    for refused in [refused, unchecked] {
        assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
        assert!(refused.body.contains("older than 2027.2"));
    }
    assert!(link.read_waiting_request().await.is_none());
}

#[tokio::test]
async fn a_runner_that_has_restarted_gets_the_keys_again_once_a_member_is_back() {
    let lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let (job, key) = deliver(&lab, &mut link, &keys).await;
    let locked = lab.shared.sign_in("ada").await;
    let path = format!("{JOBS}/{}", job.id);

    let before = locked.get(&path).await.json();
    let (mut link, keys) = restart(&lab, link, &job).await;
    let waiting = locked.get(&path).await.json();
    let is_asked = link.read_waiting_request().await.is_some();
    let (_, given) = tokio::join!(lab.get(JOBS), finish(&mut link));
    let after = loop {
        let job = locked.get(&path).await.json();
        if job["is_waiting_for_key"] == false {
            break job;
        }
    };

    assert_eq!(before["is_waiting_for_key"], false);
    assert_eq!(waiting["is_waiting_for_key"], true);
    assert_eq!(after["status"], "pending");
    assert!(!is_asked);
    assert_eq!(given.what(), format!("PUT /loke/jobs/{}/key", job.id));
    let again = keys.open(&job.id, &given.json()).unwrap();
    let text = key.seal_text(JobPart::Result, "1");
    assert_eq!(again.open_text(JobPart::Result, &text).unwrap(), "1");
    lab.get(JOBS).await;
    assert!(link.read_waiting_request().await.is_none());
}

#[tokio::test]
async fn a_runner_that_restarts_while_a_job_comes_gets_it_for_its_new_key() {
    let lab = Lab::start_encrypted().await;
    let old = JobKeys::make();
    let mut link = lab.open_sealed_link(&old).await;
    let job = lab.create_job().await;

    let (uploaded, (first, second)) = tokio::join!(lab.upload(&job), async {
        let (_, first) = take_job(&mut link, 412, b"{\"detail\": \"another run\"}").await;
        (first, finish(&mut link).await)
    });

    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    for asked in [first, second] {
        assert!(old.open(&job.id, &asked.read_form()).is_some());
    }
    assert_eq!(lab.get_job(&job).await["status"], "pending");
}

#[tokio::test]
async fn a_device_with_another_computer_gets_nothing_until_a_member_accepts_it() {
    let lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let (waiting, _) = deliver(&lab, &mut link, &keys).await;
    let id = get_project_id(&lab).await;
    let encryption = format!("/api/v1/projects/{id}/encryption");
    let ada = unlock(&lab).await;
    let before = ada.get(&encryption).await.json();
    lab.close_link(link).await;
    lab.shared.cloud.run_sql(MOVE_DEVICE).await;
    let moved = JobKeys::make();
    let mut link = Socket::open_link_with(lab.address, &moved, "cloud").await;
    let update = json!({"job_id": waiting.id, "status": "pending"});
    answer(&mut link, 200, &update).await;
    lab.wait_until_online(true).await;

    let refused = lab.ask_for_job().await;
    let params = json!({"params": {"circuits": [], "shots": 1}});
    let unchecked = lab.check(&lab.token, &params).await;
    let changed = ada.get(&encryption).await.json()["changed_devices"].clone();
    let accept = async |browser: &Browser<'_>, fingerprint: &Value| -> Answer {
        let path = format!("{encryption}/devices/loke");
        let body = json!({"fingerprint": fingerprint});
        browser.change(PUT, &path, &body).await
    };
    let later = lab.shared.sign_in("ada").await;
    let fingerprint = &changed[0]["fingerprint"];
    let locked = accept(&later, fingerprint).await;
    let other = accept(&ada, &json!("another")).await;
    let accepted = accept(&ada, fingerprint).await;
    let (job, _) = deliver(&lab, &mut link, &moved).await;

    assert_eq!(before["changed_devices"], json!([]));
    for refused in [refused, unchecked] {
        assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
        assert!(refused.body.contains("another computer"));
    }
    assert_eq!(changed[0]["device"], "loke", "{changed}");
    assert_eq!(locked.status, StatusCode::LOCKED, "{}", locked.body);
    assert_eq!(other.status, StatusCode::CONFLICT, "{}", other.body);
    assert_eq!(accepted.status, 204, "{}", accepted.body);
    assert_ne!(job.id, waiting.id);
    // The one from before was for the other computer, and stays without a key.
    assert_eq!(lab.get_job(&waiting).await["is_waiting_for_key"], true);
    assert!(link.read_waiting_request().await.is_none());
    let seen = ada.get(&encryption).await.json();
    assert_eq!(seen["changed_devices"], json!([]));
}

#[tokio::test]
async fn a_key_for_jobs_that_the_registered_runner_did_not_sign_is_not_used() {
    let lab = Lab::start_encrypted().await;
    let (keys, other) = (JobKeys::make(), JobKeys::make());
    let _link = Socket::open_link_signing(lab.address, &keys, &other, "loke").await;
    lab.wait_until_online(true).await;

    let refused = lab.ask_for_job().await;

    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
}

#[tokio::test]
async fn jobs_open_after_their_project_has_another_key_and_not_for_who_has_left() {
    let lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let id = get_project_id(&lab).await;
    let (ada, eve) = (unlock(&lab).await, sign_in(&lab.shared, "eve").await);
    let eve_id = add_member(&id, &ada, "eve", &eve).await;
    let (of_ada, _) = deliver(&lab, &mut link, &keys).await;
    let new = json!({"device": "loke", "project_id": id});
    let of_eve = eve.change(POST, JOBS, &new).await.json();
    let of_eve = Ticket {
        id: of_eve["job_id"].as_str().unwrap().to_owned(),
        token: of_eve["access_token"].as_str().unwrap().to_owned(),
    };
    let (uploaded, _) = tokio::join!(lab.upload(&of_eve), take_job(&mut link, 200, b"{}"));
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    let path = format!("{JOBS}/{}", of_eve.id);
    let before = eve.get(&path).await.json();

    let member = format!("/api/v1/projects/{id}/members/{eve_id}");
    let left = ada.change(Method::DELETE, &member, &json!({})).await;
    let (later, key) = deliver(&lab, &mut link, &keys).await;
    lab.close_link(link).await;
    let after = eve.get(&path).await.json();
    let data = eve.get("/api/v1/me/data").await.json();

    assert_eq!(left.status, 204, "{}", left.body);
    assert_eq!(before["circuit_name"], SECRET);
    for seen in [&after, &data["jobs"][0]] {
        assert_eq!(seen["circuit_name"], Value::Null, "{seen}");
        let reason = seen["locked_reason"].as_str().unwrap();
        assert!(reason.contains("only the members"), "{reason}");
    }
    for job in [&of_ada, &later] {
        assert_eq!(lab.get_job(job).await["circuit_name"], SECRET);
    }
    drop(key);
    // Nor does the token that her program has of the job.
    for part in ["circuits", "data"] {
        let path = format!("{path}/{part}");
        let own = lab.shared.cloud.get_with(&of_eve.token, &path).await;
        assert_eq!(own.status, StatusCode::LOCKED, "{}", own.body);
    }
}

#[tokio::test]
async fn nothing_that_was_changed_in_the_database_is_taken_for_what_it_was() {
    let lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let (job, _) = deliver(&lab, &mut link, &keys).await;
    let waiting = lab.create_job().await;
    let cloud = &lab.shared.cloud;

    cloud
        .run_sql("UPDATE jobs SET circuit_name = sealed_runner")
        .await;
    let changed = lab.get_job(&job).await;
    // As if the job were not encrypted, so that its program sends the circuits in the clear.
    cloud.run_sql("UPDATE jobs SET sealed_key = NULL").await;
    let sent = lab.upload(&waiting).await;
    cloud.run_sql("UPDATE project_keys SET devices = ''").await;
    let forgotten = lab.ask_for_job().await;

    let reason = changed["locked_reason"].as_str().unwrap();
    assert!(reason.contains("cannot be decrypted"), "{reason}");
    for broken in [sent, forgotten] {
        assert_eq!(broken.status, StatusCode::INTERNAL_SERVER_ERROR);
    }
    assert!(link.read_waiting_request().await.is_none());
}

#[tokio::test]
async fn ones_data_have_ones_encrypted_jobs_and_say_which_do_not_open() {
    let mut lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let (job, key) = deliver(&lab, &mut link, &keys).await;
    let result = key.seal_text(JobPart::Result, "{\"memory\": [[\"0x1\"]]}");
    lab.tell(&job, "successful", json!({"sealed_result": result}))
        .await;
    // The device has lost its file, so the result is all that there is.
    let gone = "UPDATE jobs SET data = 'missing'";
    lab.shared.cloud.run_sql(gone).await;
    lab.close_link(link).await;
    let (here, elsewhere) = (unlock(&lab).await, lab.shared.sign_in("ada").await);

    let whole = here.get("/api/v1/me/data").await.json();
    let locked = elsewhere.get("/api/v1/me/data").await.json();

    let job = &whole["jobs"][0];
    assert_eq!(job["circuit_name"], SECRET, "{job}");
    assert_eq!(job["result"], json!({"memory": [["0x1"]]}));
    assert_eq!(job["locked_reason"], Value::Null);
    let job = &locked["jobs"][0];
    assert_eq!(job["circuit_name"], Value::Null);
    let why = "the project is encrypted: give your passphrase in this browser";
    assert_eq!(job["locked_reason"], why, "{job}");
}

#[tokio::test]
async fn nothing_of_the_jobs_and_their_keys_stays_once_their_project_is_deleted() {
    let mut lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let (job, key) = deliver(&lab, &mut link, &keys).await;
    let (running, _) = deliver(&lab, &mut link, &keys).await;
    let result = json!({"sealed_result": key.seal_text(JobPart::Result, "1")});
    lab.tell(&job, "successful", result.clone()).await;
    let had = lab.shared.cloud.read_texts(&KEYS).await;
    let id = get_project_id(&lab).await;
    let project = format!("/api/v1/projects/{id}");

    let deleted = unlock(&lab).await;
    let deleted = deleted.change(Method::DELETE, &project, &json!({})).await;
    // What the device tells later is not kept either.
    lab.tell(&running, "successful", result).await;
    let ada = unlock(&lab).await;
    let shown = ada.get(&format!("{JOBS}/{}", job.id)).await.json();
    let circuits = ada.get(&format!("{JOBS}/{}/circuits", job.id)).await;

    assert_eq!(had.len(), 8);
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    for statements in [&KEYS, &KEPT] {
        let has = lab.shared.cloud.read_texts(statements).await;
        assert!(has.is_empty(), "{has:?}");
    }
    assert_eq!(lab.shared.cloud.count_files("jobs"), 0);
    assert_eq!(shown["status"], "successful", "{shown}");
    let reason = shown["locked_reason"].as_str().unwrap();
    assert!(reason.contains("was deleted"), "{reason}");
    assert_eq!(circuits.status, StatusCode::GONE, "{}", circuits.body);
}

#[tokio::test]
async fn nothing_of_the_encrypted_jobs_of_a_user_stays_once_they_are_deleted() {
    let lab = Lab::start_encrypted().await;
    let keys = JobKeys::make();
    let mut link = lab.open_sealed_link(&keys).await;
    let id = get_project_id(&lab).await;
    let (ada, eve) = (unlock(&lab).await, sign_in(&lab.shared, "eve").await);
    add_member(&id, &ada, "eve", &eve).await;
    let (of_ada, _) = deliver(&lab, &mut link, &keys).await;
    let new = json!({"device": "loke", "project_id": id});
    let made = eve.change(POST, JOBS, &new).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    let had = lab.shared.cloud.read_texts(&KEYS).await;
    lab.close_link(link).await;

    let gone = eve.change(Method::DELETE, "/api/v1/me", &json!({})).await;

    assert_eq!(gone.status, 204, "{}", gone.body);
    let has = lab.shared.cloud.read_texts(&KEYS).await;
    // Of hers the key was there twice, with the runner that may have it.
    assert_eq!((had.len(), has.len()), (7, 4), "{has:?}");
    let shown = lab.get_job(&of_ada).await;
    assert_eq!(shown["circuit_name"], SECRET, "{shown}");
}
