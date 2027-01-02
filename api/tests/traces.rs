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

//! What the programs of a cloud and a runner leave on their disks and in their databases when they are ended at any stage of a
//! job: of an encrypted project nothing that somebody wrote or measured.

use std::time::Duration;

use axum::http::Method;
use reqwest::header::{CONTENT_TYPE, COOKIE, LOCATION, ORIGIN, SET_COOKIE};
use reqwest::redirect::Policy;
use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};
use sqlx::AnyPool;
use sqlx::any::install_default_drivers;

use crate::utils::encryption::PASSPHRASE;
use crate::utils::programs::{Programs, RunnerProcess, wait_for};

const WORD: &str = "waldeinsamkeit";
/// What is in the results of a circuit that always measures 1, as the cloud and the runner store them.
const PATTERN: &str = "\"0x1\",\"0x1\"";
/// The name of what was measured, in the file of the results.
const NAME: &str = "circuit0_measurement0";
const FLIP: &str = "x q[0];\nc[0] = measure q[0];";
const SHOTS: u32 = 50;
/// So many that one sees the job run.
const MANY_SHOTS: u32 = 20_000;
const POST: Method = Method::POST;
/// What the runner has logged of a job from before its project was encrypted.
const OLD_LOGS: [&str; 2] = [
    "runner.log",
    "sim_2q/data/storage/sim_2q/job_supervisor.log",
];

/// A browser in which Ada is signed in, and a token of hers for her project.
struct Member {
    client: Client,
    url: String,
    cookie: String,
    project_id: String,
    token: String,
}

/// What was found where, at each stage.
type Traces = Vec<(&'static str, &'static str, Vec<String>)>;

impl Member {
    async fn sign_in(programs: &Programs, should_encrypt: bool) -> Self {
        let client = Client::builder().redirect(Policy::none());
        let client = client.build().unwrap();
        let link = programs.run_cloud(&["sign-in", "ada@example.com"]);
        let answer = client.get(link.trim()).send().await.unwrap();
        assert!(answer.headers().contains_key(LOCATION), "{answer:?}");
        let cookie = answer.headers()[SET_COOKIE].to_str().unwrap();
        let mut member = Self {
            client,
            url: format!("http://{}", programs.cloud_address),
            cookie: cookie.split(';').next().unwrap().to_owned(),
            project_id: String::new(),
            token: String::new(),
        };
        let projects = member.get("projects").await;
        member.project_id = read(&projects["data"][0], "id");
        if should_encrypt {
            member.encrypt().await;
        }
        let new = json!({"title": "Laptop", "project_id": member.project_id, "days": 1});
        member.token = read(&member.change("tokens", &new).await, "secret");
        member
    }

    async fn get(&self, path: &str) -> Value {
        let request = self.client.get(format!("{}/api/v1/{path}", self.url));
        receive(request.header(COOKIE, &self.cookie)).await
    }

    async fn change(&self, path: &str, body: &Value) -> Value {
        receive(self.ask(POST, path, body)).await
    }

    /// Sets a passphrase, and turns on the encryption of the project.
    async fn encrypt(&self) {
        let passphrase = json!({"passphrase": PASSPHRASE});
        self.change("me/passphrase", &passphrase).await;
        let path = format!("projects/{}/encryption", self.project_id);
        let change = json!({"is_encrypted": true});
        // It is refused until the cloud has fetched what the last job measured.
        wait_for("the encryption", async || {
            let answer = self.ask(Method::PUT, &path, &change).send().await;
            answer.unwrap().status().is_success()
        })
        .await;
    }

    fn ask(&self, method: Method, path: &str, body: &Value) -> RequestBuilder {
        let url = format!("{}/api/v1/{path}", self.url);
        let request = self.client.request(method, url);
        let request = request.header(COOKIE, &self.cookie);
        let request = request.header(ORIGIN, &self.url);
        let request = request.header(CONTENT_TYPE, "application/json");
        request.body(body.to_string())
    }

    /// Writes a circuit into a file, and keeps a version of it. Gives the path of the file in the API.
    async fn write_file(&self) -> String {
        let files = format!("projects/{}/files", self.project_id);
        let new = json!({"path": format!("{WORD}.qasm"), "content": write_circuit(FLIP)});
        let file = self.change(&files, &new).await;
        let path = format!("{files}/{}", read(&file, "id"));
        let versions = format!("{path}/versions");
        self.change(&versions, &json!({"message": WORD})).await;
        path
    }

    /// Creates a job, and begins to send it a circuit. Gives its id.
    async fn send(&self, statements: &str, shots: u32) -> (String, RequestBuilder) {
        let request = self
            .client
            .request(POST, format!("{}/api/v1/jobs", self.url));
        let new = json!({"device": "sim_2q", "project_id": self.project_id});
        let request = request.bearer_auth(&self.token);
        let request = request.header(CONTENT_TYPE, "application/json");
        let job = receive(request.body(new.to_string())).await;
        let circuit = json!({"name": WORD, "qasm": write_circuit(statements)});
        let params = json!({
            "circuits": [circuit], "shots": shots, "meas_level": 2, "meas_return": "single",
        });
        let file = json!({"job_id": job["job_id"], "params": params});
        let form = format!(
            "--edge\r\ncontent-disposition: form-data; name=\"upload_file\"; filename=\"job.json\"\r\n\r\n{file}\r\n--edge--\r\n"
        );
        let upload = self.client.post(format!("{}/api/v1/uploads", self.url));
        let upload = upload.bearer_auth(read(&job, "access_token"));
        let upload = upload.header(CONTENT_TYPE, "multipart/form-data; boundary=edge");
        (read(&job, "job_id"), upload.body(form))
    }

    /// Has the runner get a job, and gives its id.
    async fn deliver(&self, shots: u32) -> String {
        let (id, upload) = self.send(FLIP, shots).await;
        receive(upload).await;
        id
    }

    /// Waits until a job has ended, and gives it.
    async fn wait_for_end(&self, id: &str) -> Value {
        let path = format!("jobs/{id}");
        let is_over =
            |job: &Value| !["pending", "executing"].contains(&read(job, "status").as_str());
        wait_for("the end of a job", async || {
            let job = self.get(&path).await;
            is_over(&job) && (job["status"] != "successful" || !job["download_url"].is_null())
        })
        .await;
        self.get(&path).await
    }
}

#[tokio::test]
#[ignore = "needs the programs, and minutes"]
async fn nothing_of_an_encrypted_project_can_be_read_where_it_is_stored_or_logged() {
    let traces = run_jobs(true).await;

    for (stage, text, places) in traces {
        assert!(places.is_empty(), "{stage}: {text} is in {places:#?}");
    }
}

/// But for the logs of the runner and the freed pages of a database, which the design of the cloud names.
#[tokio::test]
#[ignore = "needs the programs, and a minute"]
async fn nothing_from_before_a_project_was_encrypted_can_be_read_where_it_is_stored() {
    let mut programs = Programs::start().await;
    let member = Member::sign_in(&programs, false).await;
    wait_until_online(&member).await;
    let deleted = member.write_file().await;
    receive(member.ask(Method::DELETE, &deleted, &json!({}))).await;
    member.write_file().await;
    let job = member.deliver(SHOTS).await;
    assert_eq!(member.wait_for_end(&job).await["status"], "successful");
    let (job, upload) = member.send("x q[0];", SHOTS).await;
    upload.send().await.unwrap();
    assert_eq!(member.wait_for_end(&job).await["status"], "failed");
    let mut traces = Traces::new();
    look(&programs, "before", &mut traces).await;
    assert!(traces.iter().all(|(_, _, places)| !places.is_empty()));
    traces.clear();

    member.encrypt().await;

    wait_for("the last copy in the clear", async || {
        let projects = member.get("projects").await;
        projects["data"][0]["has_clear_copies"] == false
    })
    .await;
    programs.kill_runner();
    programs.kill_cloud();
    programs.cloud_database.compact().await;
    programs.runner_database.compact().await;
    look(&programs, "encrypted", &mut traces).await;
    for (_, text, places) in traces {
        let is_old_log = |place: &String| OLD_LOGS.contains(&place.as_str());
        let others: Vec<_> = places.iter().filter(|place| !is_old_log(place)).collect();
        assert!(others.is_empty(), "{text} is in {others:#?}");
    }
}

/// So the search finds what there is.
#[tokio::test]
#[ignore = "needs the programs, and minutes"]
async fn what_is_of_another_project_is_found_at_every_stage() {
    let traces = run_jobs(false).await;

    for (stage, text, place) in [
        ("sent", WORD, "cloud/jobs/circuits"),
        ("sent", WORD, "the database of the cloud: "),
        ("received", WORD, "sim_2q/data/storage"),
        ("compiled", WORD, "sim_2q/data/storage"),
        ("running", WORD, "sim_2q/data/storage"),
        ("measured", NAME, "sim_2q/data/storage"),
        ("worked out", PATTERN, "the database of the runner: "),
        ("fetched", NAME, "cloud/jobs/data"),
        ("fetched", PATTERN, "the database of the cloud: "),
        ("failed", WORD, "the database of the cloud: "),
        ("failed", WORD, "the database of the runner: "),
        (
            "failed",
            WORD,
            "sim_2q/data/storage/sim_2q/job_supervisor.log",
        ),
    ] {
        let found = traces
            .iter()
            .find(|trace| (trace.0, trace.1) == (stage, text));
        let places = &found.unwrap().2;
        let is_there = places.iter().any(|name| name.starts_with(place));
        assert!(
            is_there,
            "{stage}: {text} is not in {place}, but in {places:#?}"
        );
    }
}

/// Ends the programs at each stage of a job, looks for what is in it, and starts them again. Every job has to go on after that as
/// far as it can.
async fn run_jobs(is_encrypted: bool) -> Traces {
    let mut programs = Programs::start().await;
    let member = Member::sign_in(&programs, is_encrypted).await;
    let runner = connect(&programs.runner_database.url).await;
    let mut traces = Traces::new();
    member.write_file().await;

    programs.hold(RunnerProcess::Api);
    let (_, upload) = member.send(FLIP, SHOTS).await;
    let sending = tokio::spawn(upload.send());
    wait_for("the circuits at the cloud", async || {
        programs.count_files("cloud/jobs/circuits") > 0
    })
    .await;
    end(&mut programs, "sent", &mut traces).await;
    sending.abort();

    programs.start_again().await;
    wait_until_online(&member).await;
    programs.hold(RunnerProcess::HeavyWorker);
    let job = member.deliver(SHOTS).await;
    wait_for_stage(&runner, &job, "PRE_PROC_Q").await;
    end(&mut programs, "received", &mut traces).await;
    go_on(&mut programs, &member, &job, "successful").await;

    book(&runner).await;
    let job = member.deliver(SHOTS).await;
    wait_for_stage(&runner, &job, "EXEC_Q").await;
    end(&mut programs, "compiled", &mut traces).await;
    sqlx::query("DELETE FROM booking")
        .execute(&runner)
        .await
        .unwrap();
    go_on(&mut programs, &member, &job, "successful").await;

    let job = member.deliver(MANY_SHOTS).await;
    wait_for_stage(&runner, &job, "EXEC_W").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    end(&mut programs, "running", &mut traces).await;
    go_on(&mut programs, &member, &job, "failed").await;

    programs.hold(RunnerProcess::LightWorker);
    let job = member.deliver(SHOTS).await;
    wait_for_stage(&runner, &job, "PST_PROC_Q").await;
    end(&mut programs, "measured", &mut traces).await;
    go_on(&mut programs, &member, &job, "successful").await;

    programs.hold(RunnerProcess::HeavyWorker);
    let job = member.deliver(SHOTS).await;
    programs.kill_cloud();
    programs.release(RunnerProcess::HeavyWorker);
    wait_for_stage(&runner, &job, "successful").await;
    programs.kill_runner();
    look(&programs, "worked out", &mut traces).await;
    let done = go_on(&mut programs, &member, &job, "successful").await;
    let memory = done["result"]["memory"][0].as_array().unwrap();
    let ones = memory.iter().filter(|outcome| *outcome == "0x1").count();
    assert!(ones > memory.len() / 2, "{memory:?}");
    assert_eq!(done["circuit_name"], WORD);
    end(&mut programs, "fetched", &mut traces).await;

    programs.start_again().await;
    wait_until_online(&member).await;
    // The first is refused as it arrives at the runner, and the second as it is compiled, which the runner logs.
    for (statements, error) in [
        (format!("{WORD} q[0];"), WORD.to_owned()),
        (
            "x q[0];".to_owned(),
            format!("circuits {WORD} measure no qubit"),
        ),
    ] {
        let (job, upload) = member.send(&statements, SHOTS).await;
        upload.send().await.unwrap();
        let failed = member.wait_for_end(&job).await;
        let reason = failed["failure_reason"].to_string();
        assert!(reason.contains(&error), "{failed}");
    }
    programs.hold(RunnerProcess::HeavyWorker);
    let job = member.deliver(SHOTS).await;
    member
        .change(&format!("jobs/{job}/cancel"), &json!({}))
        .await;
    let cancelled = member.wait_for_end(&job).await;
    assert_eq!(cancelled["cancellation_reason"], "cancelled by its user");
    end(&mut programs, "failed", &mut traces).await;
    traces
}

/// Starts the programs again, and waits until a job has ended, which has to be in this way.
async fn go_on(programs: &mut Programs, member: &Member, job: &str, status: &str) -> Value {
    programs.start_again().await;
    wait_until_online(member).await;
    let job = member.wait_for_end(job).await;
    assert_eq!(job["status"], status, "{job}");
    job
}

/// Ends all programs at once, and looks for what should not be there.
async fn end(programs: &mut Programs, stage: &'static str, traces: &mut Traces) {
    programs.kill_runner();
    programs.kill_cloud();
    look(programs, stage, traces).await;
}

async fn look(programs: &Programs, stage: &'static str, traces: &mut Traces) {
    for text in [WORD, PATTERN, NAME] {
        traces.push((stage, text, programs.find(text).await));
    }
}

/// Has another user keep the chip for themselves, so that the jobs of this one wait.
async fn book(runner: &AnyPool) {
    let now = chrono::Utc::now();
    let write = |minutes| {
        let time = now + chrono::TimeDelta::minutes(minutes);
        time.format("%Y-%m-%d %H:%M:%S%.6f").to_string()
    };
    let (start, end) = (write(-1), write(59));
    let statement = format!(
        "INSERT INTO booking (id, start_utc, end_utc, total_duration, device_name) \
         VALUES ('1', '{start}', '{end}', 3600, 'sim_2q')"
    );
    let statement = sqlx::AssertSqlSafe(statement);
    sqlx::query(statement).execute(runner).await.unwrap();
}

async fn wait_until_online(member: &Member) {
    wait_for("the link", async || {
        member.get("devices/sim_2q").await["is_online"] == true
    })
    .await;
}

/// Waits until a job is at a stage at its runner, or has a status.
async fn wait_for_stage(runner: &AnyPool, job: &str, stage: &str) {
    let statement = "SELECT COUNT(*) FROM job WHERE job_id = $1 AND $2 IN (stage, status)";
    wait_for(stage, async || {
        let query = sqlx::query_scalar(statement).bind(job).bind(stage);
        let found: i64 = query.fetch_one(runner).await.unwrap();
        found > 0
    })
    .await;
}

async fn connect(url: &str) -> AnyPool {
    install_default_drivers();
    AnyPool::connect(url).await.unwrap()
}

/// Sends a request, which has to go well, and gives the answer.
async fn receive(request: RequestBuilder) -> Value {
    let answer = request.send().await.unwrap();
    let (url, status) = (answer.url().clone(), answer.status());
    let body = answer.text().await.unwrap();
    assert!(status.is_success(), "{url}: {status} {body}");
    serde_json::from_str(&body).unwrap_or_default()
}

fn read(object: &Value, field: &str) -> String {
    let text = object[field].as_str();
    text.unwrap_or_else(|| panic!("no {field} in {object}"))
        .to_owned()
}

fn write_circuit(statements: &str) -> String {
    format!(
        "OPENQASM 3.0;\ninclude \"stdgates.inc\";\n// {WORD}\nqubit[2] q;\nbit[1] c;\n{statements}\n"
    )
}
