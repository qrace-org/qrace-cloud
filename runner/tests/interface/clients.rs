// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The registered clients: what they may do without the cloud, and what they are refused

use std::net::IpAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use qrace_runner::http::Api;
use qrace_runner::services::access;
use qrace_runner::services::access::client_signatures::{ClientRequest, get_signed_message};
use qrace_runner::services::jobs::JobStatus;
use rsa::pkcs8::DecodePrivateKey;
use rsa::{Pss, RsaPrivateKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::utils::cloud::{MockCloud, fixture};
use crate::utils::runner::*;
use crate::utils::workers::*;

const DEVICE: &str = "/system_test";
const KEYS: [&str; 3] = [
    "client_public_key.pem",
    "cloud_public_key.pem",
    "short_public_key.pem",
];
const NETWORK: &str = r#"networks = ["10.0.0.0/8", "fd00::/8"]"#;
const EXPIRY: &str = "expires_at = 2999-01-01T00:00:00Z";

/// A request that a client signs, each of whose parts a test may change
#[derive(Clone)]
struct Signed {
    client: String,
    user: String,
    nonce: String,
    timestamp: f64,
    method: &'static str,
    /// the path and its query
    target: String,
    body: String,
    address: Option<IpAddr>,
}

impl Signed {
    /// A request of the client `lab`, which is taken as it is
    fn new(method: &'static str, target: &str) -> Self {
        Self {
            client: "lab".to_owned(),
            user: String::new(),
            nonce: uuid4(),
            timestamp: now_seconds(),
            method,
            target: format!("{DEVICE}{target}"),
            body: String::new(),
            address: "10.1.2.3".parse().ok(),
        }
    }

    /// The request, for a user of the client's
    fn of(mut self, user: &str) -> Self {
        self.user = user.to_owned();
        self
    }

    /// The headers a client signs the request with
    fn headers(&self) -> Vec<(String, String)> {
        let timestamp = format!("{:.6}", self.timestamp);
        let (path, query) = self.target.split_once('?').unwrap_or((&self.target, ""));
        let message = get_signed_message(&ClientRequest {
            client_name: &self.client,
            user: &self.user,
            nonce: &self.nonce,
            timestamp: &timestamp,
            signature: "",
            method: self.method,
            path,
            query,
            body: self.body.as_bytes(),
            address: None,
        });
        let headers = [
            ("x-client-name", self.client.clone()),
            ("x-client-user", self.user.clone()),
            ("x-client-request-id", self.nonce.clone()),
            ("x-client-timestamp", timestamp),
            ("x-client-signature", sign(&message)),
        ];
        headers
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect()
    }

    /// Signs the request and sends it
    async fn send(&self, api: &TestApi) -> Response {
        self.send_with(api, &self.headers()).await
    }

    /// Sends the request with the headers, whatever they sign
    async fn send_with(&self, api: &TestApi, headers: &[(String, String)]) -> Response {
        let content_type = match self.body.starts_with('{') {
            true => ("content-type".to_owned(), "application/json".to_owned()),
            false => get_upload_form("").0,
        };
        let headers = [headers, &[content_type]].concat();
        api.send_from(
            self.address,
            self.method,
            &self.target,
            &headers,
            self.body.clone(),
        )
        .await
    }
}

/// The client's signature of the message, by RSA-PSS as other libraries make it
fn sign(message: &str) -> String {
    let pem = std::fs::read_to_string(fixture("client_private_key.pem")).expect("a key file");
    let key = RsaPrivateKey::from_pkcs8_pem(&pem).expect("a key");
    let digest = Sha256::digest(message.as_bytes());
    let signature = key
        .sign_with_rng(&mut rand::thread_rng(), Pss::new::<Sha256>(), &digest)
        .expect("a signature");
    STANDARD.encode(signature)
}

/// Registers the client `name` in the text of a clients' file, with the lines of its limits
fn entry(name: &str, limits: &[&str]) -> String {
    entry_with_key(name, "client_public_key.pem", limits)
}

/// Registers a client whose key is in the file, which is from the folder of the clients' file
fn entry_with_key(name: &str, key: &str, limits: &[&str]) -> String {
    let limits = limits.join("\n");
    format!("[clients.{name}]\npublic_key_path = \"{key}\"\n{limits}\n")
}

/// Writes the clients' file of the folder, and the keys beside it
fn write_clients(folder: &Path, text: &str) -> String {
    for key in KEYS {
        // not a copy, which has the permissions that git gave the fixture
        let pem = std::fs::read_to_string(fixture(key)).expect("a key file");
        write_protected(&folder.join(key), &pem);
    }
    let file = folder.join("clients.toml");
    write_protected(&file, text);
    file.display().to_string()
}

/// Writes a file that only its owner can write
fn write_protected(file: &Path, text: &str) {
    std::fs::write(file, text).expect("a file");
    set_mode(file, 0o644);
}

/// Sets the permissions of a file or a folder
fn set_mode(path: &Path, mode: u32) {
    let permissions = std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(path, permissions).expect("permissions");
}

/// An API whose device takes the clients of the text, and has published its calibration
async fn api_with(clients: &str) -> TestApi {
    let api = TestApi::with(0, |folder| {
        vec![("CLIENTS_FILE", write_clients(folder, clients))]
    })
    .await;
    api.publish().await;
    api
}

/// An API whose device takes the client `lab`
async fn ready() -> TestApi {
    api_with(&entry("lab", &[EXPIRY, NETWORK])).await
}

/// An upload of the job by a user of the client's
fn upload(user: &str, content: &str) -> Signed {
    let mut request = Signed::new("POST", "/jobs").of(user);
    request.body = get_upload_form(content).1;
    request
}

/// Submits a job for the client's user, and gets its id
async fn submit(api: &TestApi, user: &str) -> String {
    submit_at_level(api, user, 2).await
}

/// Submits a job of the meas_level for the client's user, and gets its id
async fn submit_at_level(api: &TestApi, user: &str, meas_level: u8) -> String {
    let job_id = uuid4();
    let job = json!({"job_id": job_id, "params": {
        "circuits": [circuit("c", "c[0] = measure $0;", 1)], "shots": 10,
        "meas_level": meas_level
    }});
    let response = upload(user, &job.to_string()).send(api).await;
    assert_eq!(response.status, 200, "{}", response.json());
    job_id
}

/// The ids of the jobs that the user of the client's is shown
async fn list_jobs(api: &TestApi, user: &str) -> Vec<Value> {
    let response = Signed::new("GET", "/jobs").of(user).send(api).await;
    let jobs = response.json()["data"].as_array().cloned();
    jobs.expect("jobs")
        .iter()
        .map(|job| job["job_id"].clone())
        .collect()
}

#[tokio::test]
async fn a_client_runs_a_job_that_cloud_is_told_nothing_of() {
    let api = ready().await;
    let mut worker = TestWorker::start(&api).await;

    let job_id = submit(&api, "ada").await;
    worker.run_until_done().await;
    let job = Signed::new("GET", &format!("/jobs/{job_id}"))
        .of("ada")
        .send(&api)
        .await;
    let results = Signed::new("GET", &format!("/logfiles/{job_id}"))
        .of("ada")
        .send(&api)
        .await;

    assert_eq!(job.json()["status"], "successful", "{}", job.json());
    assert_eq!(job.json()["user_id"], "client:lab:ada");
    assert_eq!(results.status, 200);
    assert!(job_updates(&api).is_empty());
}

#[tokio::test]
async fn a_client_gets_the_trace_of_each_measured_bit() {
    let api = ready().await;
    let mut worker = TestWorker::start(&api).await;

    let job_id = submit_at_level(&api, "ada", 0).await;
    worker.run_until_done().await;
    let job = Signed::new("GET", &format!("/jobs/{job_id}"))
        .of("ada")
        .send(&api)
        .await;

    let result = &job.json()["result"];
    assert_eq!(result["meas_level"], 0, "{}", job.json());
    assert_eq!(result["meas_return"], "avg");
    let traces = result["memory"][0].as_array().unwrap();
    assert_eq!(traces.len(), 1);
    assert!(traces[0].as_array().unwrap().len() > 100);
}

#[tokio::test]
async fn a_client_cancels_and_deletes_its_job() {
    let api = ready().await;
    let job_id = submit(&api, "").await;

    let mut cancel = Signed::new("POST", &format!("/jobs/{job_id}/cancel"));
    cancel.body = json!({"reason": "a mistake"}).to_string();
    let cancelled = cancel.send(&api).await;
    let stored = stored_jobs(&api.jobs()).await;
    let deleted = Signed::new("DELETE", &format!("/jobs/{job_id}"))
        .send(&api)
        .await;

    assert_eq!(cancelled.status, 200, "{}", cancelled.json());
    assert_eq!(stored[0].status, JobStatus::Cancelled);
    assert_eq!(deleted.status, 200, "{}", deleted.json());
    assert!(stored_jobs(&api.jobs()).await.is_empty());
}

#[tokio::test]
async fn a_cloud_that_may_not_administer_the_device_does_not_reach_a_clients_jobs() {
    let api = TestApi::with(0, |folder| {
        let clients = entry("lab", &[EXPIRY, NETWORK]);
        vec![
            ("CLIENTS_FILE", write_clients(folder, &clients)),
            ("IS_CLOUD_ADMIN_ALLOWED", "false".to_owned()),
        ]
    })
    .await;
    api.publish().await;
    let job_id = submit(&api, "").await;
    let client = stored_jobs(&api.jobs()).await[0].user_id.clone().unwrap();

    for (method, path, status) in [
        ("GET", format!("/jobs/{job_id}"), 404),
        ("GET", format!("/jobs/{job_id}/estimate"), 404),
        ("DELETE", format!("/jobs/{job_id}"), 404),
        ("DELETE", format!("/users/{client}"), 403),
    ] {
        let response = api.admin(method, &path).await;
        assert_eq!(response.status, status, "{method} {path}");
    }
    let path = format!("/jobs/{job_id}/cancel");
    let reason = json!({"reason": "mine"});
    let cancelled = api.json(&path, &cloud_admin(), &reason).await;
    assert_eq!(cancelled.status, 404);
    assert_eq!(stored_jobs(&api.jobs()).await[0].status, JobStatus::Pending);
}

#[tokio::test]
async fn a_client_reads_the_device() {
    let api = ready().await;
    for path in ["/static-properties", "/dynamic-properties"] {
        let response = Signed::new("GET", path).send(&api).await;
        assert_eq!(response.status, 200, "{path}");
    }
    let mut devices = Signed::new("GET", "");
    devices.target = "/devices".to_owned();

    assert_eq!(devices.send(&api).await.json(), json!(["system_test"]));
}

#[tokio::test]
async fn jobs_are_hidden_from_other_clients_and_from_the_clients_other_users() {
    let limits = [EXPIRY, NETWORK];
    let clients = entry("lab", &limits) + &entry("other", &limits);
    let api = api_with(&clients).await;
    let job_id = submit(&api, "ada").await;
    submit(&api, "bob").await;
    let cloud_user = api.new_user().await;
    let (cloud_job, _) = api.submit(&cloud_user).await;

    assert_eq!(list_jobs(&api, "ada").await, [json!(job_id)]);
    for path in ["jobs", "logfiles"] {
        for (client, job) in [("other", &job_id), ("lab", &cloud_job)] {
            let mut request = Signed::new("GET", &format!("/{path}/{job}")).of("ada");
            request.client = client.to_owned();
            // `other` has an `ada` of its own, who is made known by a job of theirs
            let mut own = upload("ada", &job_file(&uuid4()));
            own.client = client.to_owned();
            assert_eq!(own.send(&api).await.status, 200);

            assert_eq!(request.send(&api).await.status, 404, "{client} {path}");
        }
    }
    let of_bob = Signed::new("GET", &format!("/jobs/{job_id}")).of("bob");
    assert_eq!(of_bob.send(&api).await.status, 404);
}

#[tokio::test]
async fn a_client_is_no_admin_and_has_no_other_route() {
    let api = ready().await;
    let cloud_user = api.new_user().await;
    let (job_id, _) = api.submit(&cloud_user).await;
    submit(&api, "").await;

    let request = Signed::new("GET", &format!("/jobs/{job_id}"));
    let mut headers = request.headers();
    headers.push(("x-qrace-is-admin".to_owned(), "True".to_owned()));
    assert_eq!(request.send_with(&api, &headers).await.status, 404);

    let closed = [
        ("POST", "/token"),
        ("DELETE", "/users/a"),
        ("GET", "/bookings"),
        ("GET", "/recalibration/runs"),
        ("POST", "/recalibration/init"),
        ("POST", "/switch/off"),
    ];
    for (method, path) in closed {
        let request = Signed::new(method, path);
        let mut headers = request.headers();
        headers.push(("x-qrace-is-admin".to_owned(), "True".to_owned()));
        let response = request.send_with(&api, &headers).await;
        assert_eq!(response.status, 401, "{method} {path}");
    }
}

#[tokio::test]
async fn cloud_does_not_ask_as_the_user_of_a_client() {
    let api = ready().await;
    api.create_user("client:lab").await;

    let asked = api.get("/bookings", "client:lab").await;

    assert_eq!(asked.status, 401);
}

#[tokio::test]
async fn an_upload_is_not_read_before_its_signature_is_checked() {
    let api = ready().await;
    let mut unreadable = Signed::new("POST", "/jobs");
    unreadable.body = "no form".to_owned();
    let mut headers = unreadable.headers();
    headers.retain(|(name, _)| name != "x-client-signature");

    assert_eq!(
        unreadable.send_with(&api, &headers).await.detail(),
        "user not authenticated"
    );
    assert_eq!(unreadable.send(&api).await.status, 400);
}

#[tokio::test]
async fn only_a_client_that_may_submits_pulse_level_jobs() {
    let limits = [EXPIRY, NETWORK];
    let pulses = [EXPIRY, NETWORK, "is_pulse_allowed = true"];
    let api = api_with(&(entry("lab", &limits) + &entry("pulses", &pulses))).await;
    let body = "defcalgrammar \"openpulse\";\n\
                defcal x $0 { play(q12_drive, gaussian(0.3, 40ns, 10ns)); }\n\
                x $0;\nc[0] = measure $0;";
    let mut statuses = Vec::new();
    let mut fault_counts = Vec::new();
    for client in ["lab", "pulses"] {
        let params = json!({"circuits": [circuit("c", body, 1)], "shots": 10});
        let mut check = Signed::new("POST", "/jobs/check");
        client.clone_into(&mut check.client);
        // what a client may do is not for it to say
        check.body = json!({"params": params, "is_pulse_allowed": true}).to_string();
        let faults = check.send(&api).await.json()["faults"].clone();
        fault_counts.push(faults.as_array().unwrap().len());
        let job = json!({"job_id": uuid4(), "params": params});
        let mut request = upload("", &job.to_string());
        request.client = client.to_owned();
        statuses.push(request.send(&api).await.status.as_u16());
    }

    assert_eq!(statuses, [403, 200]);
    assert_eq!(fault_counts, [1, 0]);
}

#[tokio::test]
async fn a_request_is_refused_if_anything_signed_was_changed() {
    let api = ready().await;
    let signed = upload("ada", &job_file(&uuid4()));
    let headers = signed.headers();
    let mut changes = Vec::new();

    let mut body = signed.clone();
    body.body = get_upload_form(&job_file(&uuid4())).1;
    changes.push(("body", body, headers.clone()));
    let mut query = signed.clone();
    query.target += "?force_normal_queue=true";
    changes.push(("query", query, headers.clone()));
    for (name, value) in [
        ("x-client-user", "bob".to_owned()),
        ("x-client-request-id", uuid4()),
        ("x-client-timestamp", format!("{:.6}", now_seconds())),
        ("x-client-signature", "AAAA".to_owned()),
    ] {
        let mut changed = headers.clone();
        changed.retain(|(header, _)| header != name);
        changed.push((name.to_owned(), value));
        changes.push((name, signed.clone(), changed));
    }
    let path = Signed::new("GET", "/jobs").headers();
    changes.push(("path", Signed::new("GET", "/static-properties"), path));

    for (what, request, headers) in changes {
        let response = request.send_with(&api, &headers).await;
        assert_eq!(response.status, 401, "{what}");
        assert_eq!(response.detail(), "user not authenticated", "{what}");
    }
    assert_eq!(signed.send_with(&api, &headers).await.status, 200);
}

#[tokio::test]
async fn a_request_is_taken_once() {
    let api = ready().await;
    let request = Signed::new("GET", "/jobs");
    let headers = request.headers();
    let mut devices = Signed::new("GET", "");
    devices.target = "/devices".to_owned();

    assert_eq!(request.send_with(&api, &headers).await.status, 200);
    assert_eq!(request.send_with(&api, &headers).await.status, 401);
    assert_eq!(devices.send(&api).await.status, 200);
    assert_eq!(devices.send(&api).await.status, 401);
}

#[tokio::test]
async fn a_request_is_taken_once_whatever_the_setting_of_its_age() {
    let clients = entry("lab", &[EXPIRY, NETWORK]);
    let api = TestApi::with(0, |folder| {
        vec![
            ("CLIENTS_FILE", write_clients(folder, &clients)),
            ("CLOUD_NONCE_TTL", "inf".to_owned()),
        ]
    })
    .await;
    let request = Signed::new("GET", "/jobs");
    let mut old = Signed::new("GET", "/jobs");
    old.timestamp -= 400.0;

    assert_eq!(request.send(&api).await.status, 200);
    access::nonces::delete_expired(&api.db).await.unwrap();
    assert_eq!(request.send(&api).await.status, 401);
    assert_eq!(old.send(&api).await.status, 401);
}

#[tokio::test]
async fn a_request_is_refused_from_where_when_or_whom_it_may_not_come() {
    let expired = entry("old", &["expires_at = 2020-01-01T00:00:00Z", NETWORK]);
    let api = api_with(&(entry("lab", &[EXPIRY, NETWORK]) + &expired)).await;
    let from = |address: Option<&str>| {
        let mut request = Signed::new("GET", "/jobs");
        request.address = address.map(|address| address.parse().unwrap());
        request
    };
    let at = |seconds: f64| {
        let mut request = Signed::new("GET", "/jobs");
        request.timestamp += seconds;
        request
    };
    let by = |client: &str| {
        let mut request = Signed::new("GET", "/jobs");
        request.client = client.to_owned();
        request
    };
    let mut unnamed_device = Signed::new("GET", "/jobs");
    unnamed_device.target = "/jobs".to_owned();
    let cases = [
        ("a network of its own", from(Some("fd00::1")), 200),
        ("IPv4 in IPv6", from(Some("::ffff:10.0.0.1")), 200),
        ("another network", from(Some("192.168.0.1")), 401),
        ("no address", from(None), 401),
        ("a clock a little ahead", at(10.0), 200),
        ("the future", at(60.0), 401),
        ("the past", at(-NONCE_TTL - 1.0), 401),
        ("no time", at(f64::NAN), 401),
        ("an unknown client", by("unknown"), 401),
        ("an expired client", by("old"), 401),
        ("no client", by(""), 401),
        ("a path without the device", unnamed_device, 401),
        ("a bad user", Signed::new("GET", "/jobs").of("a:b"), 401),
    ];
    for (what, request, status) in cases {
        assert_eq!(request.send(&api).await.status, status, "{what}");
    }
}

#[tokio::test]
async fn another_key_is_refused() {
    let clients = entry_with_key("lab", "cloud_public_key.pem", &[EXPIRY, NETWORK]);
    let api = api_with(&clients).await;

    assert_eq!(Signed::new("GET", "/jobs").send(&api).await.status, 401);
}

#[tokio::test]
async fn a_client_taken_out_of_the_file_is_refused_at_once() {
    let api = ready().await;
    assert_eq!(Signed::new("GET", "/jobs").send(&api).await.status, 200);

    for text in ["", "not TOML"] {
        write_clients(api.folder.path(), text);
        assert_eq!(Signed::new("GET", "/jobs").send(&api).await.status, 401);
    }
}

#[tokio::test]
async fn a_device_takes_no_client_unless_told_to() {
    let api = TestApi::start().await;

    assert_eq!(Signed::new("GET", "/jobs").send(&api).await.status, 401);
}

#[tokio::test]
async fn a_runner_does_not_start_with_a_clients_file_that_is_wrong() {
    let with_key = |key: &str| entry_with_key("lab", key, &[EXPIRY, NETWORK]);
    let cases = [
        (entry("lab", &[EXPIRY]), "networks"),
        (entry("lab", &[NETWORK]), "expires_at"),
        (entry("lab", &["expires_at = 2027-01-01", NETWORK]), "time"),
        (entry("lab", &[EXPIRY, NETWORK, "admin = true"]), "admin"),
        (entry("'a b'", &[EXPIRY, NETWORK]), "a b"),
        (with_key("short_public_key.pem"), "3072"),
        (with_key("none.pem"), "none.pem"),
    ];
    for (clients, reason) in cases {
        let error = start_with(&clients, &[]).await.unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
}

#[tokio::test]
async fn a_runner_does_not_start_with_clients_that_others_can_register() {
    let clients = entry("lab", &[EXPIRY, NETWORK]);
    for open in ["clients.toml", "client_public_key.pem", ""] {
        for mode in [0o775, 0o757] {
            let error = start_with(&clients, &[(open, mode)]).await.unwrap_err();
            assert!(error.contains("others than its owner"), "{open} {error}");
        }
    }
    assert_eq!(start_with(&clients, &[]).await, Ok(()));
}

#[tokio::test]
async fn a_runner_does_not_start_with_a_link_to_clients_that_others_can_register() {
    let open = tempfile::tempdir().expect("a folder");
    write_clients(open.path(), &entry("lab", &[EXPIRY, NETWORK]));
    set_mode(open.path(), 0o777);
    let folder = tempfile::tempdir().expect("a folder");
    let link = folder.path().join("clients.toml");
    std::os::unix::fs::symlink(open.path().join("clients.toml"), &link).expect("a link");
    let cloud = MockCloud::start().await;

    let extra = [("CLIENTS_FILE", link.to_str().expect("a path"))];
    let devices = settings(folder.path(), DEVICES[0], &cloud.url, &extra);
    let error = Api::start(&devices).await.err().expect("a refusal");

    assert!(
        error.to_string().contains("others than its owner"),
        "{error}"
    );
}

/// Starts an API with the clients' file of the text, and the permissions of the files in its folder,
/// or of the folder itself where no file is named, or gets why it does not start
async fn start_with(clients: &str, modes: &[(&str, u32)]) -> Result<(), String> {
    let folder = tempfile::tempdir().expect("a folder");
    let cloud = MockCloud::start().await;
    let file = write_clients(folder.path(), clients);
    for (name, mode) in modes {
        set_mode(&folder.path().join(name), *mode);
    }
    let extra = [("CLIENTS_FILE", file.as_str())];
    let devices = settings(folder.path(), DEVICES[0], &cloud.url, &extra);
    match Api::start(&devices).await {
        Ok(_) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}
