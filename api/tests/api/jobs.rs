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

//! Jobs, from the program that sends one to the device that runs it, and back.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use futures_util::StreamExt;
use num_complex::Complex64;
use qrace_control::dataset::{self, Attributes, Axis, Dataset, Values, Variable};
use serde_json::{Value, json};

use crate::utils::browser::{Browser, SharedCloud, read_change, watch};
use crate::utils::cloud::Answer;
use crate::utils::runner::{Asked, Socket, describe_device, encrypt};

const POST: Method = Method::POST;
const DELETE: Method = Method::DELETE;
const JOBS: &str = "/api/v1/jobs";
/// A cloud with a device that has told of itself, and a program that asks for jobs on it.
struct Lab {
    shared: SharedCloud,
    address: SocketAddr,
    /// Of Ada, for her own project.
    token: String,
    events: Socket,
}

/// A job as the program that asked for it knows it.
struct Ticket {
    id: String,
    token: String,
}

impl Lab {
    async fn start(more: &str) -> Self {
        let shared = SharedCloud::start_with_devices(more, &["loke", "thor"]).await;
        let address = shared.cloud.serve().await;
        let ada = shared.sign_in("ada").await;
        let project = get_project(&ada).await;
        let token = ada.create_token(project["id"].as_str()).await;
        let mut events = Socket::open(address, "ws", "loke").await.unwrap();
        events.tell("initialized", describe_device("loke")).await;
        Self {
            shared,
            address,
            token,
            events,
        }
    }

    /// Opens the link of the device, and waits until the cloud has it.
    async fn open_link(&self) -> Socket {
        let link = Socket::open(self.address, "links", "loke").await.unwrap();
        self.wait_until_online(true).await;
        link
    }

    async fn close_link(&self, link: Socket) {
        link.close().await;
        self.wait_until_online(false).await;
    }

    async fn wait_until_online(&self, is_online: bool) {
        while self.get("/api/v1/devices/loke").await["is_online"] != is_online {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    }

    async fn get(&self, path: &str) -> Value {
        self.shared.cloud.get_with(&self.token, path).await.json()
    }

    async fn ask_for_job(&self) -> Answer {
        let new = json!({"device": "loke", "calibration_date": null});
        let path = format!("{JOBS}/");
        self.shared
            .cloud
            .send_with(&self.token, POST, &path, &new)
            .await
    }

    async fn create_job(&self) -> Ticket {
        let answer = self.ask_for_job().await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        let job = answer.json();
        assert_eq!(job["upload_url"], "http://127.0.0.1:8012/api/v1/uploads");
        Ticket {
            id: job["job_id"].as_str().unwrap().to_owned(),
            token: job["access_token"].as_str().unwrap().to_owned(),
        }
    }

    async fn upload(&self, job: &Ticket) -> Answer {
        self.upload_file(&job.token, &write_file(&job.id)).await
    }

    async fn upload_file(&self, token: &str, file: &str) -> Answer {
        let form = format!(
            "--edge\r\ncontent-disposition: form-data; name=\"upload_file\"; filename=\"job.json\"\r\n\r\n{file}\r\n--edge--\r\n"
        );
        let request = Request::post("/api/v1/uploads")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "multipart/form-data; boundary=edge")
            .body(Body::from(form));
        self.shared.cloud.send(request.unwrap()).await
    }

    /// Creates a job, and has the device take it.
    async fn deliver_job(&self, link: &mut Socket) -> Ticket {
        let job = self.create_job().await;
        let (uploaded, _) = tokio::join!(self.upload(&job), take_job(link, 200, b"{}"));
        assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
        job
    }

    /// Has the jobs be there for long, so that they can have run for long.
    async fn grow_old(&self) {
        let cloud = &self.shared.cloud;
        cloud.run_sql("UPDATE jobs SET created_at = 0").await;
    }

    /// Has circuits checked that are not a job.
    async fn check(&self, token: &str, body: &Value) -> Answer {
        let path = "/api/v1/devices/loke/check";
        self.shared.cloud.send_with(token, POST, path, body).await
    }

    /// Asks over HTTP for what a job measured, as the answer comes piece by piece there.
    async fn download(&self, job: &Ticket) -> reqwest::Response {
        let url = format!("http://{}{JOBS}/{}/data", self.address, job.id);
        let request = reqwest::Client::new().get(url).bearer_auth(&job.token);
        request.send().await.unwrap()
    }

    async fn get_job(&self, job: &Ticket) -> Value {
        self.get(&format!("{JOBS}/{}", job.id)).await
    }

    async fn tell(&mut self, job: &Ticket, status: &str, more: Value) -> Value {
        let mut update = json!({"job_id": job.id, "device": "loke", "status": status});
        let fields = more.as_object().unwrap().clone();
        update.as_object_mut().unwrap().extend(fields);
        self.events.tell("job_updated", update).await
    }
}

/// Keeps a file in someone's own project, and gives its id and that of its version.
async fn add_version(browser: &Browser<'_>) -> (Value, Value) {
    let project = get_project(browser).await;
    let files = format!("/api/v1/projects/{}/files", project["id"].as_str().unwrap());
    let new = json!({"path": "bell.qasm"});
    let file = browser.change(POST, &files, &new).await.json()["id"].clone();
    let versions = format!("{files}/{}/versions", file.as_str().unwrap());
    let version = browser.change(POST, &versions, &json!({})).await;
    (file, version.json()["id"].clone())
}

/// The file of a job with one circuit, whose qubit was measured in two shots.
fn make_data() -> Vec<u8> {
    let circuits = json!([{"name": "bell", "num_clbits": 1, "measurements": [[2, 0]]}]);
    let shots = Axis {
        values: vec![0.0, 1.0],
        attributes: Attributes::new(),
    };
    let points = Variable {
        axes: vec!["shot".to_owned()],
        values: Values::Complex(vec![Complex64::new(0.5, -1.0), Complex64::new(1.5, 1.0)]),
        attributes: Attributes::new(),
    };
    let file = Dataset {
        attributes: Attributes::from([("circuits".to_owned(), circuits)]),
        axes: [("shot".to_owned(), shots)].into(),
        variables: [("circuit0_measurement0".to_owned(), points)].into(),
    };
    dataset::to_npz(&file).unwrap()
}

/// Answers for the runner while the cloud delivers a job, and gives the request for a token and the one with the job.
async fn take_job(link: &mut Socket, status: u16, body: &[u8]) -> (Asked, Asked) {
    let claims = give_token(link).await;
    let job = link.read_request().await;
    link.answer(&job, status, body).await;
    (claims, job)
}

/// Answers the cloud when it asks for a token, and gives what it asked.
async fn give_token(link: &mut Socket) -> Asked {
    let asked = link.read_request().await;
    assert_eq!(asked.what(), "POST /loke/token");
    let answer = json!({"access_token": encrypt("a-job-token"), "token_type": "bearer"});
    link.answer(&asked, 200, answer.to_string().as_bytes())
        .await;
    asked
}

/// Answers what the cloud asks next, and gives what it was.
async fn answer(link: &mut Socket, status: u16, body: &Value) -> Asked {
    let asked = link.read_request().await;
    link.answer(&asked, status, body.to_string().as_bytes())
        .await;
    asked
}

/// Answers the cloud that there is no such thing, and gives what it asked.
async fn refuse(link: &mut Socket) -> String {
    let asked = link.read_request().await;
    link.answer(&asked, 404, b"{}").await;
    asked.what()
}

fn write_file(job_id: &str) -> String {
    let circuit = json!({"name": "bell", "qasm": "OPENQASM 3.0;", "num_clbits": 1});
    json!({"job_id": job_id, "params": {"circuits": [circuit], "shots": 2}}).to_string()
}

async fn get_project(browser: &Browser<'_>) -> Value {
    browser.get("/api/v1/projects").await.json()["data"][0].clone()
}

#[tokio::test]
async fn a_job_goes_to_its_device_and_what_it_measured_comes_back() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.create_job().await;

    let (uploaded, (claims, delivered)) =
        tokio::join!(lab.upload(&job), take_job(&mut link, 200, b"{}"));
    lab.tell(&job, "executing", json!({})).await;
    let running = lab.get_job(&job).await;
    let done = json!({
        "result": {"memory": [[[[0.1, 1.000_000_000_000_000_2]]]], "shots": 1, "meas_level": 1},
        "timestamps": {"execution": {"started": "2027-01-01T00:00:00Z", "finished": "2027-01-01T00:00:02Z"}},
        "actual_duration": 2.0,
    });
    lab.grow_old().await;
    let reply = lab.tell(&job, "successful", done.clone()).await;
    // The answer may be lost, and then it comes again.
    lab.tell(&job, "successful", done.clone()).await;
    let ended = lab.get_job(&job).await;
    let data = ended["download_url"].as_str().unwrap();
    let data = data.strip_prefix("http://127.0.0.1:8012").unwrap();
    let (file, fetched) = tokio::join!(lab.shared.cloud.get_with(&job.token, data), async {
        give_token(&mut link).await;
        let asked = link.read_request().await;
        link.answer(&asked, 200, b"all of it").await;
        asked
    });
    // This time it is the cloud's own.
    let again = lab.shared.cloud.get_with(&lab.token, data).await;

    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    assert_eq!(claims.json()["job_id"], job.id);
    assert_eq!(claims.json()["is_pulse_allowed"], false);
    assert_eq!(delivered.what(), "POST /loke/jobs");
    assert_eq!(
        delivered.head["headers"]["authorization"],
        "Bearer a-job-token"
    );
    let form = String::from_utf8(delivered.body).unwrap();
    assert!(form.contains(&write_file(&job.id)), "{form}");
    assert_eq!(running["status"], "executing");
    assert_eq!(reply["status"], "success", "{reply}");
    assert_eq!(ended["status"], "successful");
    assert_eq!(ended["result"], done["result"]);
    assert_eq!(ended["qpu_seconds"], 2.0);
    assert_eq!(fetched.what(), format!("GET /loke/logfiles/{}", job.id));
    assert_eq!(file.body, "all of it");
    assert_eq!(again.body, "all of it");
    let ada = lab.shared.sign_in("ada").await;
    assert_eq!(get_project(&ada).await["qpu_seconds"], 58.0);
}

#[tokio::test]
async fn a_device_that_is_not_online_takes_no_job() {
    let mut lab = Lab::start("").await;
    let offline = lab.ask_for_job().await;
    let _link = lab.open_link().await;
    lab.events
        .tell("switched_off", json!({"date": "2027-01-01T00:00:00Z"}))
        .await;
    let off = lab.ask_for_job().await;

    for refused in [offline, off] {
        assert_eq!(refused.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(refused.json()["detail"], "loke is not available now");
    }
    assert_eq!(lab.get(JOBS).await["data"], json!([]));
}

#[tokio::test]
async fn a_job_fails_if_its_device_goes_away_before_the_circuits_come() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let switched_off = lab.create_job().await;
    let left = lab.create_job().await;

    // A device that is switched off gives tokens, but takes no jobs.
    let (off, _) = tokio::join!(lab.upload(&switched_off), take_job(&mut link, 503, b"{}"));
    lab.close_link(link).await;
    let gone = lab.upload(&left).await;
    let twice = lab.upload(&left).await;

    let message = "loke is not available now";
    for (uploaded, job) in [(off, switched_off), (gone, left)] {
        assert_eq!(uploaded.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(uploaded.json()["detail"], message);
        let failed = lab.get_job(&job).await;
        assert_eq!(failed["status"], "failed");
        assert_eq!(failed["failure_reason"], message);
        // The device has nothing of it, and is not asked.
        let path = format!("{JOBS}/{}", job.id);
        let cloud = &lab.shared.cloud;
        let deleted = cloud.send_with(&lab.token, DELETE, &path, &json!({})).await;
        assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.body);
    }
    assert_eq!(twice.status, StatusCode::CONFLICT, "{}", twice.body);
}

#[tokio::test]
async fn a_job_whose_answer_was_lost_is_sought_and_not_sent_again() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.create_job().await;

    let (uploaded, ()) = tokio::join!(lab.upload(&job), async {
        give_token(&mut link).await;
        link.read_request().await;
        link.close().await;
    });
    lab.wait_until_online(false).await;
    let mut link = lab.open_link().await;
    let early = refuse(&mut link).await;
    lab.close_link(link).await;
    let waiting = lab.get_job(&job).await;
    // So long ago that it arrives no more.
    let cloud = &lab.shared.cloud;
    cloud.run_sql("UPDATE jobs SET updated_at = 0").await;
    let mut link = lab.open_link().await;
    let late = refuse(&mut link).await;
    while lab.get_job(&job).await["status"] == "pending" {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    let failed = lab.get_job(&job).await;

    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    let asked = format!("GET /loke/jobs/{}", job.id);
    assert_eq!([early, late], [asked.clone(), asked]);
    assert_eq!(waiting["status"], "pending");
    assert_eq!(failed["failure_reason"], "it did not reach the device");
}

#[tokio::test]
async fn circuits_that_a_device_does_not_run_are_refused_in_its_words() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.create_job().await;
    let refusal = br#"{"detail": {"message": "there is no q7", "circuit_index": 0, "line": 4, "column": null}}"#;

    let (uploaded, _) = tokio::join!(lab.upload(&job), take_job(&mut link, 422, refusal));
    let failed = lab.get_job(&job).await;
    // The device has nothing of it, and is not asked.
    let ada = lab.shared.sign_in("ada").await;
    let path = format!("{JOBS}/{}", job.id);
    let deleted = ada.change(DELETE, &path, &json!({})).await;

    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.body);
    assert_eq!(uploaded.status, StatusCode::BAD_REQUEST);
    let fault = json!({"detail": "there is no q7", "circuit_index": 0, "line": 4});
    assert_eq!(uploaded.json(), fault);
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["failure_reason"], "there is no q7");
}

#[tokio::test]
async fn circuits_are_checked_without_a_job() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let params = json!({"circuits": [{"name": "bell", "qasm": "h $0"}], "shots": 2});
    let fault = json!({"message": "expected ';'", "circuit_index": 0, "line": 1, "column": 4});
    let mut whole = fault.clone();
    whole["message"] = json!("too long together");
    for name in ["circuit_index", "line", "column"] {
        whole[name] = Value::Null;
    }
    let found = json!({"faults": [fault, whole]});
    let body = json!({"params": params});
    let check = || lab.check(&lab.token, &body);

    let (faulty, asked) = tokio::join!(check(), answer(&mut link, 200, &found));
    let nothing = json!({"faults": []});
    let (fine, _) = tokio::join!(check(), answer(&mut link, 200, &nothing));
    let nonsense = json!({"detail": "Invalid file: params"});
    let (nonsense, _) = tokio::join!(check(), answer(&mut link, 400, &nonsense));
    let (old, _) = tokio::join!(check(), answer(&mut link, 405, &nothing));
    let busy = json!({"detail": "too many circuits to check"});
    let (busy, _) = tokio::join!(check(), answer(&mut link, 429, &busy));
    let (off, _) = tokio::join!(check(), answer(&mut link, 503, &nothing));
    lab.close_link(link).await;
    let gone = check().await;

    assert_eq!(asked.what(), "POST /loke/jobs/check");
    let sent = json!({"params": params, "is_pulse_allowed": false});
    assert_eq!(asked.json(), sent);
    assert_eq!(faulty.status, StatusCode::OK, "{}", faulty.body);
    let told = json!({"faults": [fault, {"message": "too long together"}]});
    assert_eq!(faulty.json(), told);
    assert_eq!(fine.json(), nothing);
    assert_eq!(nonsense.status, StatusCode::BAD_REQUEST);
    assert_eq!(nonsense.json()["detail"], "Invalid file: params");
    assert_eq!(old.status, StatusCode::BAD_GATEWAY);
    let too_old = "the runner of loke is too old to check circuits";
    assert_eq!(old.json()["detail"], too_old);
    assert_eq!(busy.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(busy.json()["detail"], "too many circuits to check");
    for unavailable in [off, gone] {
        assert_eq!(unavailable.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(unavailable.json()["detail"], "loke is not available now");
    }
    assert_eq!(lab.get(JOBS).await["data"], json!([]));
}

#[tokio::test]
async fn circuits_are_checked_for_those_who_may_run_them() {
    let lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let ada = lab.shared.sign_in("ada").await;
    let eve = lab.shared.sign_in("eve").await;
    let project = get_project(&ada).await["id"].clone();
    let token = eve.create_token(None).await;
    let body = json!({"params": {}});

    let stranger = lab.check("none", &body).await;
    let nameless = lab.check(&token, &body).await;
    let foreign = lab
        .check(&token, &json!({"params": {}, "project_id": project}))
        .await;
    let large = lab
        .check(&token, &json!({"params": "a".repeat(1 << 20)}))
        .await;
    let cloud = &lab.shared.cloud;
    cloud.run_sql("UPDATE projects SET qpu_us = 0").await;
    let poor = lab.check(&lab.token, &body).await;

    assert_eq!(stranger.status, StatusCode::UNAUTHORIZED);
    assert_eq!(nameless.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(foreign.status, StatusCode::NOT_FOUND, "{}", foreign.body);
    assert_eq!(large.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(poor.status, StatusCode::FORBIDDEN, "{}", poor.body);
}

#[tokio::test]
async fn a_user_has_one_check_of_circuits_at_a_time() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let body = json!({"params": {}});
    let nothing = json!({"faults": []});

    let (first, second) = tokio::join!(lab.check(&lab.token, &body), async {
        let asked = link.read_request().await;
        let second = lab.check(&lab.token, &body).await;
        link.answer(&asked, 200, nothing.to_string().as_bytes())
            .await;
        second
    });
    let (third, _) = tokio::join!(
        lab.check(&lab.token, &body),
        answer(&mut link, 200, &nothing)
    );

    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(second.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(third.status, StatusCode::OK, "{}", third.body);
}

#[tokio::test]
async fn one_who_hangs_up_has_no_other_check_while_the_device_makes_theirs() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let body = json!({"params": {}});

    tokio::select! {
        _ = link.read_request() => {}
        _ = lab.check(&lab.token, &body) => panic!("the device has not answered"),
    }
    let second = lab.check(&lab.token, &body).await;

    assert_eq!(second.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_job_is_cancelled_here_or_by_the_device_that_has_it() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let waiting = lab.create_job().await;
    let cancel = |job: &Ticket| format!("/api/v1/uploads/{}/cancel", job.id);
    let reason = json!({"reason": "a mistake"});
    let cloud = &lab.shared.cloud;
    let here = cloud
        .send_with(&waiting.token, POST, &cancel(&waiting), &reason)
        .await;
    let twice = cloud
        .send_with(&waiting.token, POST, &cancel(&waiting), &reason)
        .await;
    let job = lab.deliver_job(&mut link).await;

    let path = cancel(&job);
    let nothing = json!({});
    let (there, asked) = tokio::join!(
        lab.shared
            .cloud
            .send_with(&job.token, POST, &path, &nothing),
        async {
            let asked = link.read_request().await;
            link.answer(&asked, 200, b"{}").await;
            asked
        }
    );
    // The device had begun it, and tells how long it ran once that is over.
    lab.grow_old().await;
    let late = json!({"actual_duration": 0.5, "cancellation_reason": "a mistake"});
    lab.tell(&job, "cancelled", late).await;
    let ended = lab.get_job(&job).await;

    assert_eq!(here.status, StatusCode::OK, "{}", here.body);
    assert_eq!(twice.status, StatusCode::CONFLICT, "{}", twice.body);
    assert_eq!(
        lab.get_job(&waiting).await["cancellation_reason"],
        "a mistake"
    );
    assert_eq!(there.status, StatusCode::OK, "{}", there.body);
    assert_eq!(asked.what(), format!("POST /loke/jobs/{}/cancel", job.id));
    assert_eq!(ended["status"], "cancelled");
    assert_eq!(ended["result"], Value::Null);
    assert_eq!(ended["qpu_seconds"], 0.5);
}

#[tokio::test]
async fn a_job_is_seen_by_its_user_and_administrators_only() {
    let lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let job = lab.create_job().await;
    let other = lab.create_job().await;
    let path = format!("{JOBS}/{}", job.id);
    let ada = lab.shared.sign_in("ada").await;
    let bob = lab.shared.sign_in("bob").await;
    let root = lab.shared.sign_in("root").await;
    let bob_project = get_project(&bob).await["id"].clone();
    let bob_token = bob.create_token(bob_project.as_str()).await;
    let cloud = &lab.shared.cloud;

    assert_eq!(ada.get(&path).await.json()["job_id"], job.id);
    assert_eq!(root.get(&path).await.json()["job_id"], job.id);
    for refused in [
        bob.get(&path).await,
        cloud.get_with(&bob_token, &path).await,
        cloud
            .get_with(&other.token, &format!("{path}/circuits"))
            .await,
        bob.change(DELETE, &path, &json!({})).await,
        bob.change(POST, &format!("{path}/cancel"), &json!({}))
            .await,
    ] {
        assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
    }
    // The token of a job is for that job alone.
    let read = cloud.get_with(&job.token, &path).await;
    assert_eq!(read.status, StatusCode::UNAUTHORIZED, "{}", read.body);
    let file = write_file(&job.id);
    for (token, status) in [
        (&lab.token, StatusCode::UNAUTHORIZED),
        (&other.token, StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let answer = lab.upload_file(token, &file).await;
        assert_eq!(answer.status, status, "{}", answer.body);
    }
    assert_eq!(bob.get(JOBS).await.json()["data"], json!([]));
    let all = format!("{JOBS}?all=true");
    assert_eq!(bob.get(&all).await.status, StatusCode::FORBIDDEN);
    let all = root.get(&all).await.json();
    assert_eq!(all["data"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn an_administrator_sees_of_a_job_of_another_what_running_the_cloud_takes() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.deliver_job(&mut link).await;
    lab.grow_old().await;
    let done = json!({
        "result": {"memory": [["0x1", "0x0"]], "shots": 2, "meas_level": 2},
        "timestamps": {"execution": {"started": "2027-01-01T00:00:00Z", "finished": "2027-01-01T00:00:02Z"}},
        "actual_duration": 2.0,
    });
    lab.tell(&job, "successful", done).await;
    let path = format!("{JOBS}/{}", job.id);
    let whole = lab.get_job(&job).await;
    let root = lab.shared.sign_in("root").await;

    let seen = root.get(&path).await.json();
    let listed = root.get(&format!("{JOBS}?all=true")).await.json();
    let deleted = root.change(DELETE, &path, &json!({})).await;

    let mut outside = json!({});
    for field in [
        "job_id",
        "device",
        "project_id",
        "user_id",
        "circuit_count",
        "shots",
        "status",
        "timestamps",
        "qpu_seconds",
        "created_at",
        "updated_at",
    ] {
        assert!(!whole[field].is_null(), "{field}: {whole}");
        outside[field] = whole[field].clone();
    }
    assert_eq!(seen, outside);
    assert_eq!(listed["data"], json!([outside]));
    assert_eq!(deleted.status, StatusCode::FORBIDDEN, "{}", deleted.body);
    assert_eq!(whole["circuit_name"], "bell");
    assert_eq!(whole["result"]["shots"], 2);
}

#[tokio::test]
async fn an_administrator_cancels_the_job_of_another() {
    let lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let job = lab.create_job().await;
    let root = lab.shared.sign_in("root").await;
    let path = format!("{JOBS}/{}/cancel", job.id);

    let cancelled = root.change(POST, &path, &json!({})).await;

    assert_eq!(cancelled.status, StatusCode::OK, "{}", cancelled.body);
    assert_eq!(cancelled.json()["status"], "cancelled");
    assert_eq!(cancelled.json()["cancellation_reason"], Value::Null);
    assert_eq!(
        lab.get_job(&job).await["cancellation_reason"],
        "cancelled by an administrator"
    );
}

#[tokio::test]
async fn a_device_says_how_many_jobs_wait_for_it() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    lab.create_job().await;
    let running = lab.deliver_job(&mut link).await;
    lab.tell(&running, "executing", json!({})).await;
    for _ in 0..2 {
        lab.deliver_job(&mut link).await;
    }

    let listed = lab.get("/api/v1/devices").await["data"][0].clone();
    let alone = lab.get("/api/v1/devices/loke").await;

    assert_eq!(listed["waiting_jobs"], 2);
    assert_eq!(alone, listed);
}

#[tokio::test]
async fn a_device_says_when_a_waiting_job_is_likely_to_start() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.deliver_job(&mut link).await;
    let path = format!("{JOBS}/{}/estimate", job.id);
    let estimate = json!({"starts_at": "2027-01-01T00:00:00Z"});

    let (waiting, asked) = tokio::join!(lab.get(&path), answer(&mut link, 200, &estimate));
    lab.tell(&job, "executing", json!({})).await;
    let running = lab.get(&path).await;

    assert_eq!(asked.what(), format!("GET /loke/jobs/{}/estimate", job.id));
    assert_eq!(waiting, estimate);
    assert_eq!(running, json!({"starts_at": null}));
}

#[tokio::test]
async fn everyone_who_looks_hears_that_another_number_of_jobs_waits() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let eve = lab.shared.sign_in("eve").await;
    let mut of_eve = watch(lab.address, &eve.cookie).await.bytes_stream();
    let cloud = &lab.shared.cloud.cloud;
    cloud.tell_what_changed().await;

    lab.deliver_job(&mut link).await;
    lab.deliver_job(&mut link).await;
    cloud.tell_what_changed().await;
    cloud.tell_what_changed().await;

    let heard = read_change(&of_eve.next().await.unwrap().unwrap());
    assert_eq!(heard, json!({"kind": "queue", "device": "loke"}));
    let more = tokio::time::timeout(Duration::from_millis(100), of_eve.next()).await;
    assert!(more.is_err(), "{more:?}");
}

#[tokio::test]
async fn a_job_names_the_version_of_the_file_that_it_ran() {
    let lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let ada = lab.shared.sign_in("ada").await;
    let eve = lab.shared.sign_in("eve").await;
    let project = get_project(&ada).await;
    let (file, version) = add_version(&ada).await;
    let (_, of_eve) = add_version(&eve).await;
    let new = |version: &Value| json!({"device": "loke", "project_id": project["id"], "file_version_id": version});

    let refused = ada.change(POST, JOBS, &new(&of_eve)).await;
    let created = ada.change(POST, JOBS, &new(&version)).await;

    assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let job = format!("{JOBS}/{}", created.json()["job_id"].as_str().unwrap());
    let source = json!({"file_id": file, "version_id": version});
    assert_eq!(ada.get(&job).await.json()["source"], source);
    let files = format!("/api/v1/projects/{}/files", project["id"].as_str().unwrap());
    let file = format!("{files}/{}", file.as_str().unwrap());
    ada.change(DELETE, &file, &json!({})).await;
    assert!(ada.get(&job).await.json().get("source").is_none());
}

#[tokio::test]
async fn a_list_says_what_the_circuits_of_each_job_are() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let delivered = lab.deliver_job(&mut link).await;
    let awaited = lab.create_job().await;

    let jobs = lab.get(JOBS).await["data"].as_array().unwrap().clone();

    let shape = |id: &str| {
        let job = jobs.iter().find(|job| job["job_id"] == id).unwrap();
        ["circuit_name", "circuit_count", "shots"].map(|key| job[key].clone())
    };
    assert_eq!(shape(&delivered.id), [json!("bell"), json!(1), json!(2)]);
    assert_eq!(shape(&awaited.id), [const { Value::Null }; 3]);
}

#[tokio::test]
async fn jobs_are_listed_the_newest_first_and_by_what_is_asked_for() {
    let mut lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let mut ids = Vec::new();
    for _ in 0..3 {
        let job = lab.create_job().await;
        ids.push(job.id.clone());
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        if ids.len() == 1 {
            lab.tell(&job, "successful", json!({"result": {"memory": []}}))
                .await;
        }
    }
    ids.reverse();

    let list = async |query: &str| {
        let answer = lab.get(&format!("{JOBS}{query}")).await;
        let jobs = answer["data"].as_array().unwrap().clone();
        assert!(jobs.iter().all(|job| job["result"].is_null()));
        jobs.iter()
            .map(|job| job["job_id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };

    assert_eq!(list("").await, ids);
    assert_eq!(list("?skip=1&limit=1").await, ids[1..2]);
    assert_eq!(list("?status=successful").await, ids[2..]);
    assert_eq!(list("?device=thor").await, Vec::<String>::new());
}

#[tokio::test]
async fn a_job_needs_a_project_with_time_and_a_place() {
    let lab = Lab::start("limits.open_jobs_per_project = 1\n").await;
    let _link = lab.open_link().await;
    let ada = lab.shared.sign_in("ada").await;
    let project = get_project(&ada).await;
    let free = ada.create_token(None).await;
    let cloud = &lab.shared.cloud;
    let ask = async |token: &str, body: Value| cloud.send_with(token, POST, JOBS, &body).await;

    let none = ask(&free, json!({"device": "loke"})).await;
    let foreign = ask(&lab.token, json!({"device": "loke", "project_id": "x"})).await;
    let unknown = ask(&lab.token, json!({"device": "odin"})).await;
    let named = ask(
        &free,
        json!({"device": "loke", "project_id": project["id"]}),
    )
    .await;
    let second = lab.ask_for_job().await;
    cloud.run_sql("DELETE FROM jobs").await;
    cloud.run_sql("UPDATE projects SET qpu_us = 0").await;
    let poor = lab.ask_for_job().await;

    assert_eq!(none.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(foreign.status, StatusCode::FORBIDDEN);
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(named.status, StatusCode::CREATED, "{}", named.body);
    assert_eq!(second.status, StatusCode::CONFLICT, "{}", second.body);
    assert_eq!(poor.status, StatusCode::FORBIDDEN);
    assert!(poor.body.contains("no time left"), "{}", poor.body);
}

#[tokio::test]
async fn a_job_costs_no_more_time_than_has_passed() {
    let mut lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let job = lab.create_job().await;

    lab.tell(&job, "failed", json!({"actual_duration": 1e300}))
        .await;

    let cost = lab.get_job(&job).await["qpu_seconds"].as_f64().unwrap();
    assert!((0.0..60.0).contains(&cost), "{cost}");
}

#[tokio::test]
async fn the_jobs_of_a_device_cost_no_more_together_than_the_time_that_has_passed() {
    let mut lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let first = lab.create_job().await;
    let second = lab.create_job().await;
    let cloud = &lab.shared.cloud;
    cloud
        .run_sql("UPDATE jobs SET created_at = created_at - 100000")
        .await;

    let mut costs = Vec::new();
    for (job, claimed) in [(first, 40.0), (second, 1e300)] {
        lab.tell(&job, "failed", json!({"actual_duration": claimed}))
            .await;
        costs.push(lab.get_job(&job).await["qpu_seconds"].as_f64().unwrap());
    }

    assert!((costs[0] - 40.0).abs() < 1e-6, "{costs:?}");
    assert!((60.0..80.0).contains(&costs[1]), "{costs:?}");
}

#[tokio::test]
async fn a_project_that_keeps_too_much_deletes_before_it_goes_on() {
    let lab = Lab::start("limits.max_project_bytes = 10\n").await;
    let mut link = lab.open_link().await;
    let job = lab.create_job().await;
    tokio::join!(lab.upload(&job), take_job(&mut link, 422, b"{}"));
    let path = format!("{JOBS}/{}", job.id);

    let full = lab.ask_for_job().await;
    let deleted = lab
        .shared
        .sign_in("ada")
        .await
        .change(DELETE, &path, &json!({}))
        .await;
    let after = lab.ask_for_job().await;

    assert_eq!(full.status, StatusCode::CONFLICT);
    assert!(full.body.contains("delete jobs"), "{}", full.body);
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.body);
    assert_eq!(after.status, StatusCode::CREATED, "{}", after.body);
}

#[tokio::test]
async fn what_was_measured_is_read_one_measurement_at_a_time() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.deliver_job(&mut link).await;
    lab.tell(&job, "successful", json!({})).await;
    let path = format!("{JOBS}/{}/measurements", job.id);

    let (list, ()) = tokio::join!(lab.get(&path), async {
        give_token(&mut link).await;
        let asked = link.read_request().await;
        link.answer(&asked, 200, &make_data()).await;
    });
    let signal = lab.get(&format!("{path}/circuit0_measurement0")).await;
    let missing = format!("{path}/circuit0_measurement1");
    let missing = lab.shared.cloud.get_with(&lab.token, &missing).await;

    let measurement = json!({
        "name": "circuit0_measurement0", "circuit": "bell", "circuit_index": 0, "qubit": "q2", "clbit": 0,
    });
    assert_eq!(list, json!([measurement]));
    assert_eq!(
        signal,
        json!({"i": [0.5, 1.5], "q": [-1.0, 1.0], "count": 2, "stride": 1})
    );
    assert_eq!(missing.status, StatusCode::NOT_FOUND, "{}", missing.body);
}

#[tokio::test]
async fn a_file_that_is_too_large_is_not_kept() {
    let mut lab = Lab::start("limits.max_data_bytes = 5\n").await;
    let mut link = lab.open_link().await;
    let job = lab.deliver_job(&mut link).await;
    lab.tell(&job, "successful", json!({})).await;
    let path = format!("{JOBS}/{}/data", job.id);

    let (answer, ()) = tokio::join!(lab.shared.cloud.get_with(&job.token, &path), async {
        give_token(&mut link).await;
        let asked = link.read_request().await;
        link.answer(&asked, 200, b"six...").await;
    });

    assert_eq!(answer.status, StatusCode::NOT_FOUND, "{}", answer.body);
    // The circuits alone.
    assert_eq!(lab.shared.cloud.count_files("jobs"), 1);
}

#[tokio::test]
async fn a_file_is_read_by_many_while_it_comes_once() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.deliver_job(&mut link).await;
    lab.tell(&job, "successful", json!({})).await;

    let (mut first, file) = tokio::join!(lab.download(&job), async {
        give_token(&mut link).await;
        let file = link.read_request().await;
        link.begin_file(&file, 10).await;
        link.send_piece(&file, b"all ").await;
        file
    });
    let beginning = first.chunk().await.unwrap().unwrap();
    let second = lab.download(&job).await;
    link.send_piece(&file, b"of it.").await;
    link.send_piece(&file, b"").await;

    assert_eq!(first.headers()["content-length"], "10");
    assert_eq!(first.headers()["content-type"], "application/octet-stream");
    assert_eq!(&beginning[..], b"all ");
    assert_eq!(first.text().await.unwrap(), "of it.");
    assert_eq!(second.text().await.unwrap(), "all of it.");
}

#[tokio::test]
async fn a_file_comes_to_its_end_when_the_one_who_asked_has_left() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.deliver_job(&mut link).await;
    lab.tell(&job, "successful", json!({})).await;

    let (left, file) = tokio::join!(lab.download(&job), async {
        give_token(&mut link).await;
        let file = link.read_request().await;
        link.begin_file(&file, 10).await;
        file
    });
    drop(left);
    link.send_piece(&file, b"all of it.").await;
    link.send_piece(&file, b"").await;
    let after = lab.download(&job).await;

    assert_eq!(after.text().await.unwrap(), "all of it.");
}

#[tokio::test]
async fn a_part_of_a_file_is_not_taken_for_the_whole() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.deliver_job(&mut link).await;
    lab.tell(&job, "successful", json!({})).await;

    let (broken, ()) = tokio::join!(async { lab.download(&job).await.text().await }, async {
        give_token(&mut link).await;
        let file = link.read_request().await;
        link.begin_file(&file, 10).await;
        link.send_piece(&file, b"all ").await;
        link.send_piece(&file, b"").await;
    });
    let (again, ()) = tokio::join!(async { lab.download(&job).await.text().await }, async {
        give_token(&mut link).await;
        let file = link.read_request().await;
        link.answer(&file, 200, b"all of it.").await;
    });

    assert!(broken.is_err(), "{broken:?}");
    assert_eq!(again.unwrap(), "all of it.");
}

#[tokio::test]
async fn a_job_is_deleted_while_the_file_of_another_comes() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let old = lab.deliver_job(&mut link).await;
    let job = lab.deliver_job(&mut link).await;
    for ended in [&old, &job] {
        lab.tell(ended, "successful", json!({})).await;
    }
    let (response, file) = tokio::join!(lab.download(&job), async {
        give_token(&mut link).await;
        let file = link.read_request().await;
        link.begin_file(&file, 10).await;
        file
    });

    let path = format!("{JOBS}/{}", old.id);
    let nothing = json!({});
    let (deleted, ()) = tokio::join!(
        lab.shared
            .cloud
            .send_with(&lab.token, DELETE, &path, &nothing),
        async {
            let asked = link.read_request().await;
            link.answer(&asked, 200, b"null").await;
        }
    );
    link.send_piece(&file, b"all of it.").await;
    link.send_piece(&file, b"").await;

    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.body);
    assert_eq!(response.text().await.unwrap(), "all of it.");
}

#[tokio::test]
async fn nothing_is_left_of_a_user_who_goes_while_a_file_comes() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.deliver_job(&mut link).await;
    lab.tell(&job, "successful", json!({})).await;
    let ada = lab.shared.sign_in("ada").await;
    let path = format!("{JOBS}/{}/data", job.id);
    let nothing = json!({});

    let (_, gone, asked) = tokio::join!(
        lab.shared.cloud.get_with(&job.token, &path),
        ada.change(DELETE, "/api/v1/me", &nothing),
        async {
            give_token(&mut link).await;
            let file = link.read_request().await;
            // Time enough to delete her, if nothing waited for the file.
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            link.answer(&file, 200, b"all of it").await;
            link.read_request().await
        }
    );

    assert_eq!(gone.status, StatusCode::NO_CONTENT, "{}", gone.body);
    assert_eq!(lab.shared.cloud.count_files("jobs"), 0);
    assert!(asked.what().starts_with("DELETE /loke/users/"));
}

#[tokio::test]
async fn a_runner_tells_only_of_the_jobs_of_its_device() {
    let lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let job = lab.create_job().await;
    let mut thor = Socket::open(lab.address, "ws", "thor").await.unwrap();

    let update =
        json!({"job_id": job.id, "device": "loke", "status": "failed", "actual_duration": 9});
    let reply = thor.tell("job_updated", update).await;

    assert_eq!(reply["status"], "error");
    let job = lab.get_job(&job).await;
    assert_eq!(
        (&job["status"], &job["qpu_seconds"]),
        (&json!("pending"), &Value::Null)
    );
}

#[tokio::test]
async fn a_job_runs_only_if_it_still_may_when_its_circuits_come() {
    let lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let job = lab.create_job().await;
    let cloud = &lab.shared.cloud;
    cloud.run_sql("UPDATE projects SET qpu_us = 0").await;

    let refused = lab.upload(&job).await;

    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
    let failed = lab.get_job(&job).await;
    assert_eq!(failed["status"], "failed");
    let reason = failed["failure_reason"].as_str().unwrap();
    assert!(reason.contains("no time left"), "{reason}");
}

#[tokio::test]
async fn a_project_has_no_more_open_jobs_than_it_may_however_fast_they_come() {
    let lab = Lab::start("limits.open_jobs_per_project = 3\n").await;
    let _link = lab.open_link().await;

    let answers = futures_util::future::join_all((0..8).map(|_| lab.ask_for_job())).await;
    let created = answers
        .iter()
        .filter(|answer| answer.status == StatusCode::CREATED);
    assert_eq!(created.count(), 3);

    let cloud = &lab.shared.cloud;
    cloud.run_sql("DELETE FROM jobs").await;
    // A second of time is enough for one job, which may take more.
    cloud.run_sql("UPDATE projects SET qpu_us = 1000000").await;
    assert_eq!(lab.ask_for_job().await.status, StatusCode::CREATED);
    assert_eq!(lab.ask_for_job().await.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn a_device_that_may_have_a_job_is_told_that_it_is_cancelled() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.create_job().await;
    let path = format!("/api/v1/uploads/{}/cancel", job.id);
    let nothing = json!({});
    let cloud = &lab.shared.cloud;

    // The link is lost before the device has said that it took the job.
    let (uploaded, ()) = tokio::join!(lab.upload(&job), async {
        give_token(&mut link).await;
        link.read_request().await;
        link.close().await;
    });
    lab.wait_until_online(false).await;
    let offline = cloud.send_with(&job.token, POST, &path, &nothing).await;
    let mut link = Socket::open(lab.address, "links", "loke").await.unwrap();
    // The cloud cannot know, so it asks.
    let again = link.read_request().await;
    let update = json!({"job_id": job.id, "device": "loke", "status": "pending"});
    link.answer(&again, 200, update.to_string().as_bytes())
        .await;
    let (cancelled, asked) =
        tokio::join!(cloud.send_with(&job.token, POST, &path, &nothing), async {
            let asked = link.read_request().await;
            link.answer(&asked, 200, b"{}").await;
            asked
        });

    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    assert_eq!(offline.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(again.what(), format!("GET /loke/jobs/{}", job.id));
    assert_eq!(cancelled.status, StatusCode::OK, "{}", cancelled.body);
    assert_eq!(asked.what(), format!("POST /loke/jobs/{}/cancel", job.id));
}

#[tokio::test]
async fn a_cancelled_job_stays_while_it_may_still_arrive_at_its_device() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.create_job().await;
    let path = format!("{JOBS}/{}", job.id);
    let cancel = format!("/api/v1/uploads/{}/cancel", job.id);
    let nothing = json!({});
    let cloud = &lab.shared.cloud;

    // The device has a fault, and nobody knows whether before or after it took the job.
    tokio::join!(lab.upload(&job), take_job(&mut link, 500, b"{}"));
    let (cancelled, _) = tokio::join!(
        cloud.send_with(&job.token, POST, &cancel, &nothing),
        refuse(&mut link)
    );
    let delete = async || cloud.send_with(&lab.token, DELETE, &path, &nothing).await;
    let (early, _) = tokio::join!(delete(), refuse(&mut link));
    cloud.run_sql("UPDATE jobs SET updated_at = 0").await;
    let (late, _) = tokio::join!(delete(), refuse(&mut link));

    assert_eq!(cancelled.status, StatusCode::OK, "{}", cancelled.body);
    assert_eq!(early.status, StatusCode::CONFLICT, "{}", early.body);
    assert_eq!(late.status, StatusCode::NO_CONTENT, "{}", late.body);
}

#[tokio::test]
async fn a_text_that_no_database_keeps_harms_nothing() {
    let mut lab = Lab::start("").await;
    let _link = lab.open_link().await;
    let job = lab.create_job().await;
    let failure = json!({"failure_reason": "a\u{0}fault", "result": {"memory": ["\u{0}"]}});

    let path = format!("/api/v1/uploads/{}/cancel", job.id);
    let reason = json!({"reason": "a\u{0}mistake"});
    let cloud = &lab.shared.cloud;
    let refused = cloud.send_with(&job.token, POST, &path, &reason).await;
    let sought = cloud
        .get_with(&lab.token, &format!("{JOBS}?device=%00"))
        .await;
    let nameless = json!({"device": "loke", "name": "loke", "last_calibrated": "\u{0}"});
    lab.events.tell("recalibrated", nameless).await;
    let reply = lab.tell(&job, "failed", failure).await;

    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_ne!(sought.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(reply["status"], "success", "{reply}");
    assert_eq!(lab.get_job(&job).await["failure_reason"], "afault");
}

#[tokio::test]
async fn a_deleted_job_is_gone_here_and_at_its_device() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let job = lab.deliver_job(&mut link).await;
    let path = format!("{JOBS}/{}", job.id);
    let circuits = format!("{path}/circuits");
    let nothing = json!({});
    let cloud = &lab.shared.cloud;

    let kept = cloud.get_with(&job.token, &circuits).await;
    let early = cloud.send_with(&lab.token, DELETE, &path, &nothing).await;
    lab.tell(&job, "failed", json!({"failure_reason": "a fault"}))
        .await;
    let cloud = &lab.shared.cloud;
    let (deleted, asked) = tokio::join!(
        cloud.send_with(&lab.token, DELETE, &path, &nothing),
        async {
            let asked = link.read_request().await;
            link.answer(&asked, 200, b"null").await;
            asked
        }
    );
    let after = cloud.get_with(&lab.token, &path).await;

    assert_eq!(kept.body, write_file(&job.id));
    assert_eq!(early.status, StatusCode::CONFLICT, "{}", early.body);
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.body);
    assert_eq!(asked.what(), format!("DELETE /loke/jobs/{}", job.id));
    assert_eq!(after.status, StatusCode::NOT_FOUND);
    assert_eq!(lab.shared.cloud.count_files("jobs"), 0);
}

#[tokio::test]
async fn a_device_is_asked_after_a_job_it_says_nothing_of() {
    let lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let lost = lab.deliver_job(&mut link).await;
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let done = lab.deliver_job(&mut link).await;
    link.close().await;
    lab.shared
        .cloud
        .run_sql("UPDATE jobs SET updated_at = 0")
        .await;

    // Whoever comes back is asked at once.
    let mut link = Socket::open(lab.address, "links", "loke").await.unwrap();
    let first = link.read_request().await;
    link.answer(&first, 404, b"{\"detail\": \"no such job\"}")
        .await;
    let second = link.read_request().await;
    let update =
        json!({"job_id": done.id, "status": "failed", "failure_reason": "it broke"}).to_string();
    link.answer(&second, 200, update.as_bytes()).await;
    while lab.get_job(&done).await["status"] == "pending" {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }

    assert_eq!(first.what(), format!("GET /loke/jobs/{}", lost.id));
    let lost = lab.get_job(&lost).await;
    assert_eq!(lost["failure_reason"], "the device has lost it");
    assert_eq!(lab.get_job(&done).await["failure_reason"], "it broke");
}

#[tokio::test]
async fn the_statistics_tell_what_was_done_and_not_by_whom() {
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let first = lab.deliver_job(&mut link).await;
    let second = lab.create_job().await;
    lab.grow_old().await;
    let times = json!({"execution": {"started": "2027-01-01T10:00:00Z", "finished": null}});
    let update = json!({"actual_duration": 1.5, "timestamps": times});
    lab.tell(&first, "successful", update).await;
    lab.shared
        .cloud
        .run_sql("UPDATE jobs SET calibration_date = CASE WHEN status = 'successful' THEN '2027-01-01T09:00:00Z' ELSE 'Ada''s chip' END")
        .await;
    let ada = lab.shared.sign_in("ada").await;
    let root = lab.shared.sign_in("root").await;
    let user = ada.get("/api/v1/me").await.json();
    let list = async |query: &str| {
        let path = format!("/api/v1/statistics/jobs{query}");
        root.get(&path).await.json().as_array().unwrap().clone()
    };
    let cloud = &lab.shared.cloud;

    let too_new = list("").await;
    // Long ago, the first job before the second.
    cloud
        .run_sql("UPDATE jobs SET updated_at = CASE WHEN status = 'successful' THEN 0 ELSE 1 END")
        .await;
    let all = list("").await;
    let rest = list(&format!("?since=1970-01-01T00:00:00Z&after={}", first.id)).await;
    let choice = json!({"is_in_statistics": false});
    let chosen = ada
        .change(Method::PUT, "/api/v1/me/statistics", &choice)
        .await;
    let nameless = list("?limit=1").await;
    let forbidden = ada.get("/api/v1/statistics/jobs").await;

    assert!(too_new.is_empty(), "{too_new:?}");
    let ids: Vec<_> = all.iter().map(|row| &row["job_id"]).collect();
    assert_eq!(ids, [&first.id, &second.id]);
    let row = &all[0];
    assert_eq!(
        (&row["status"], &row["qpu_seconds"]),
        (&json!("successful"), &json!(1.5))
    );
    assert_eq!(
        (&row["circuit_count"], &row["shots"]),
        (&json!(1), &json!(2))
    );
    assert_eq!(
        row["timestamps"]["execution"]["started"],
        "2027-01-01T10:00:00Z"
    );
    assert_eq!(row["calibration_date"], "2027-01-01T09:00:00Z");
    assert_eq!(all[1]["calibration_date"], Value::Null);
    assert_eq!(row["user"], all[1]["user"]);
    assert!(row["user"].is_string() && row["project"].is_string());
    let text = json!(all).to_string();
    assert!(!text.contains(user["id"].as_str().unwrap()), "{text}");
    assert_eq!(rest, all[1..]);
    assert_eq!(chosen.json()["is_in_statistics"], false);
    assert_eq!(
        (&nameless[0]["user"], &nameless[0]["project"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(forbidden.status, StatusCode::FORBIDDEN);
}

/// How fast a large file comes, and whether the others wait for it. Run by hand:
///
/// ```sh
/// cargo test --release a_large_file -- --ignored --nocapture
/// ```
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, for a release build"]
async fn a_large_file_comes_at_once_and_holds_up_nobody() {
    const LENGTH: usize = 1 << 30;
    let mut lab = Lab::start("").await;
    let mut link = lab.open_link().await;
    let waiting = lab.deliver_job(&mut link).await;
    let job = lab.deliver_job(&mut link).await;
    lab.tell(&job, "successful", json!({})).await;
    let started = Instant::now();

    let download = async {
        let mut response = lab.download(&job).await;
        let mut length = 0;
        let mut first = None;
        while let Some(piece) = response.chunk().await.unwrap() {
            first.get_or_insert_with(|| started.elapsed());
            length += piece.len();
        }
        (length, first.unwrap(), started.elapsed())
    };
    let laboratory = async {
        give_token(&mut link).await;
        let file = link.read_request().await;
        link.begin_file(&file, LENGTH).await;
        let piece = vec![7; 64 * 1024];
        for _ in 0..LENGTH / piece.len() {
            link.send_piece(&file, &piece).await;
            if let Some(other) = link.read_waiting_request().await {
                link.answer(&other, 200, br#"{"starts_at": null}"#).await;
            }
        }
        link.send_piece(&file, b"").await;
    };
    let others = async {
        let mut slowest = Duration::ZERO;
        for _ in 0..10 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let asked = Instant::now();
            lab.get(&format!("{JOBS}/{}/estimate", waiting.id)).await;
            slowest = slowest.max(asked.elapsed());
        }
        slowest
    };
    let ((length, first, last), (), slowest) = tokio::join!(download, laboratory, others);

    assert_eq!(length, LENGTH);
    println!("first byte {first:?}, last byte {last:?}, slowest other request {slowest:?}");
}
