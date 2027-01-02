// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The jobs of encrypted projects, which the runner opens only while it has the key that the cloud gives it

use std::path::Path;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use qrace_runner::http::Api;
use qrace_runner::libs::circuits::{CircuitError, Refusal};
use qrace_runner::libs::crypto::{JobKey, JobPart, Key, KeyPair};
use qrace_runner::services::jobs::{JobStatus, Stage};
use serde_json::{Value, json};

use crate::utils::runner::*;
use crate::utils::workers::*;

/// A word in the name and in a comment of the circuit, and nowhere else
const SECRET: &str = "bartimaeus";
/// The register of each shot of the circuit: x on the one qubit, and the others 0
const MEASURED: &str = "0x5555";
const SIM_1Q: usize = 1;

/// A runner that was started with a pair, and a job of an encrypted project for it
struct Encrypted {
    api: TestApi,
    worker: TestWorker,
    user: String,
    job_id: String,
    key: JobKey,
}

impl Encrypted {
    /// Starts a runner, and encrypts a job for it
    async fn start() -> Self {
        let (api, pair) = (TestApi::of(SIM_1Q).await, KeyPair::generate());
        let worker = TestWorker::start(&api).await;
        let job_id = uuid4();
        let mut encrypted = Self {
            user: api.new_user().await,
            key: JobKey::new(&job_id, Key::read(&[7; 32]).unwrap()),
            api,
            worker,
            job_id,
        };
        encrypted.restart(&pair).await;
        encrypted
    }

    /// Starts the API and the worker with the pair, as `qrace-runner start` does
    async fn restart(&mut self, pair: &KeyPair) {
        let api = Api::start(&self.api.devices).await.expect("an API");
        self.api.router = api.with_job_keys(pair).router();
        self.worker.dispatcher.devices[0].job_keys = Some(Arc::new(pair.clone()));
    }

    /// The public key and the pair that the runner has now
    fn pair(&self) -> Arc<KeyPair> {
        self.worker.device().job_keys.expect("a pair")
    }

    /// Uploads the job, encrypted for the runner
    async fn upload(&self) -> Response {
        self.upload_as(&self.write_upload(&self.pair())).await
    }

    /// Uploads a file as the job
    async fn upload_as(&self, file: &Value) -> Response {
        let token = self.api.token(&self.user, &self.job_id).await;
        self.api.upload(&token, &file.to_string(), "").await
    }

    /// The file that the cloud uploads for a runner of the pair
    fn write_upload(&self, pair: &KeyPair) -> Value {
        let file = write_job(&self.job_id);
        let sealed = self.key.seal_file(JobPart::Circuits, file.as_bytes());
        json!({
            "job_id": self.job_id,
            "sealed_key": self.key.seal_for(pair).unwrap(),
            "sealed_for": pair.public(),
            "sealed_file": STANDARD.encode(sealed),
        })
    }

    /// Gives the job its key again, encrypted for a runner of the pair
    async fn give_key(&self, pair: &KeyPair) -> Response {
        let path = format!("/jobs/{}/key", self.job_id);
        let body = json!({
            "sealed_key": self.key.seal_for(pair).unwrap(), "sealed_for": pair.public()
        });
        let from = cloud_user(&self.user);
        self.api.send_json("PUT", &path, &from, &body).await
    }

    /// The job as the runner has it
    async fn get(&self) -> qrace_runner::services::jobs::Job {
        self.api.jobs().get_one(&self.job_id).await.expect("a job")
    }

    /// Where the word and what is measured are in what the runner keeps
    fn find_secrets(&self) -> (Vec<String>, Vec<String>) {
        let folder = self.api.folder.path();
        (find_text(folder, SECRET), find_text(folder, MEASURED))
    }
}

/// A job file whose circuit has the word, and a register that is known
fn write_job(job_id: &str) -> String {
    let gates: Vec<String> = (0..8)
        .map(|bit| format!("c[{}] = measure $0;", 2 * bit))
        .collect();
    let body = format!("// {SECRET}\nx $0;\n{}", gates.join("\n"));
    let circuit = circuit(SECRET, &body, 16);
    json!({"job_id": job_id, "params": {"circuits": [circuit], "shots": 10}}).to_string()
}

/// The files below the folder that have the text, as it is, compressed in the results file or not
fn find_text(folder: &Path, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(find_text(&path, text));
        } else if has_text(&std::fs::read(&path).unwrap(), text) {
            found.push(path.display().to_string());
        }
    }
    found
}

fn has_text(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[tokio::test]
async fn what_is_kept_of_an_encrypted_job_is_unreadable_after_each_stage() {
    let mut encrypted = Encrypted::start().await;

    let answer = encrypted.upload().await;
    assert_eq!(answer.status, 200, "{}", answer.json());
    for stage in [Stage::PreProcQ, Stage::ExecQ, Stage::PstProcQ] {
        assert_eq!(encrypted.get().await.stage, stage);
        assert_eq!(encrypted.find_secrets(), (vec![], vec![]), "{stage:?}");
        encrypted.worker.run_one().await;
    }
    encrypted.worker.run().await;

    let job = encrypted.get().await;
    assert_eq!(job.status, JobStatus::Successful, "{job:?}");
    assert_eq!(encrypted.find_secrets(), (vec![], vec![]));
    assert!(job.result.is_none());
    let sealed = job.sealed_result.unwrap();
    let result = encrypted.key.open_text(JobPart::Result, &sealed).unwrap();
    assert!(
        result.contains(SECRET) && result.contains(MEASURED),
        "{}",
        *result
    );
    let told = job_updates(&encrypted.api);
    assert_eq!(told.last().unwrap()["sealed_result"], sealed);
    assert!(!json!(told).to_string().contains(SECRET));
    let pool = encrypted.worker.device().settings.log_file_pool();
    let file = std::fs::read(pool.join(format!("{}.npz", encrypted.job_id))).unwrap();
    let opened = encrypted.key.open_file(JobPart::Measurements, &file);
    assert!(opened.unwrap().starts_with(b"PK"));
}

#[tokio::test]
async fn what_is_kept_of_another_job_is_as_readable_as_ever() {
    let mut encrypted = Encrypted::start().await;
    let file = serde_json::from_str(&write_job(&encrypted.job_id)).unwrap();

    let answer = encrypted.upload_as(&file).await;
    assert_eq!(answer.status, 200, "{}", answer.json());
    encrypted.worker.run().await;

    let job = encrypted.get().await;
    assert_eq!(job.status, JobStatus::Successful, "{job:?}");
    let (words, measured) = encrypted.find_secrets();
    assert!(words.len() > 2 && !measured.is_empty(), "{words:?}");
    let told = serde_json::to_value(&job).unwrap();
    assert!(told.get("sealed_result").is_none() && told.get("sealed_reason").is_none());
}

#[tokio::test]
async fn why_an_encrypted_job_failed_is_told_to_who_has_its_key_alone() {
    let mut encrypted = Encrypted::start().await;
    encrypted.worker.hook(|hooks| {
        let fail = |_: &str| {
            let refusal = Refusal::new(format!("no {SECRET}"));
            Err(CircuitError::Unsupported(refusal).into())
        };
        hooks.before_run = Some(Arc::new(fail));
    });

    encrypted.upload().await;
    encrypted.worker.run().await;

    let job = encrypted.get().await;
    assert_eq!(
        (job.status, &job.failure_reason),
        (JobStatus::Failed, &None)
    );
    let reason = job.sealed_reason.unwrap();
    let reason = encrypted.key.open_text(JobPart::Reason, &reason).unwrap();
    assert!(reason.contains(SECRET), "{}", *reason);
    assert_eq!(encrypted.find_secrets().0, [""; 0]);
    let log = encrypted.worker.device().settings.job_supervisor_log();
    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.contains(&encrypted.job_id), "{log}");
}

#[tokio::test]
async fn a_job_waits_for_its_key_after_a_restart_while_others_run() {
    for stages in 0..3 {
        let mut encrypted = Encrypted::start().await;
        encrypted.upload().await;
        for _ in 0..stages {
            encrypted.worker.run_one().await;
        }
        let waiting = encrypted.get().await.stage;
        let pair = KeyPair::generate();
        encrypted.restart(&pair).await;
        let other = submit_timed(&encrypted.api, &encrypted.user, 1.0).await;

        encrypted.worker.run().await;

        let of_other = encrypted.api.jobs().get_one(&other).await.unwrap();
        assert_eq!(of_other.status, JobStatus::Successful);
        assert_eq!(encrypted.get().await.stage, waiting);
        let path = format!("/jobs/{}/estimate", encrypted.job_id);
        let estimate = encrypted.api.get(&path, &encrypted.user).await;
        assert_eq!(estimate.both(), (200, json!({"starts_at": null})));
        let stale = encrypted.give_key(&KeyPair::generate()).await;
        assert_eq!(stale.status, 412, "{}", stale.json());
        let given = encrypted.give_key(&pair).await;
        assert_eq!(given.status, 200, "{}", given.json());
        encrypted.worker.run().await;
        assert_eq!(encrypted.get().await.status, JobStatus::Successful);
    }
}

#[tokio::test]
async fn a_job_whose_key_never_comes_is_cancelled_or_fails_as_any_other() {
    for stages in 0..3 {
        let mut encrypted = Encrypted::start().await;
        encrypted
            .worker
            .set(|settings| settings.max_execution_queue_time = 60);
        encrypted.upload().await;
        for _ in 0..stages {
            encrypted.worker.run_one().await;
        }
        encrypted.restart(&KeyPair::generate()).await;

        set_updated_long_ago(&encrypted.api, &encrypted.job_id, 30).await;
        encrypted.worker.run().await;
        assert!(!encrypted.get().await.status.is_terminal());
        set_updated_long_ago(&encrypted.api, &encrypted.job_id, 90).await;
        encrypted.worker.run().await;

        let job = encrypted.get().await;
        assert_eq!(job.status, JobStatus::Failed);
        let reason = job.failure_reason.unwrap();
        assert!(reason.starts_with("waited longer than 60 s"), "{reason}");
    }
    let encrypted = Encrypted::start().await;
    encrypted.upload().await;
    let path = format!("/jobs/{}/cancel", encrypted.job_id);
    let from = cloud_user(&encrypted.user);
    let plain = json!({"reason": SECRET});
    let refused = encrypted.api.json(&path, &from, &plain).await;
    let sealed = encrypted.key.seal_text(JobPart::Reason, SECRET);
    let body = json!({"sealed_reason": sealed});
    let from = cloud_user(&encrypted.user);
    let cancelled = encrypted.api.json(&path, &from, &body).await;

    assert_eq!(refused.status, 400, "{}", refused.json());
    assert_eq!(cancelled.status, 200, "{}", cancelled.json());
    let job = encrypted.get().await;
    assert_eq!(job.status, JobStatus::Cancelled);
    assert_eq!(
        (job.cancellation_reason, job.sealed_reason),
        (None, Some(sealed))
    );
}

#[tokio::test]
async fn a_job_that_this_runner_cannot_open_is_refused() {
    let encrypted = Encrypted::start().await;
    let pair = encrypted.pair();
    let fine = encrypted.write_upload(&pair);
    let mut of_other = encrypted.write_upload(&KeyPair::generate());
    let stale = encrypted.upload_as(&of_other).await;
    of_other["sealed_for"] = json!(pair.public());
    let wrong = encrypted.upload_as(&of_other).await;
    let mut broken = fine.clone();
    broken["sealed_file"] = json!(STANDARD.encode([0; 100]));
    let broken = encrypted.upload_as(&broken).await;
    let mut more = fine.clone();
    more["params"] = json!({});
    let more = encrypted.upload_as(&more).await;
    let without_pair = Api::start(&encrypted.api.devices).await.unwrap();
    let mut encrypted = encrypted;
    encrypted.api.router = without_pair.router();
    let by_hand = encrypted.upload_as(&fine).await;

    for (answer, status) in [
        (stale, 412),
        (wrong, 400),
        (broken, 400),
        (more, 400),
        (by_hand, 412),
    ] {
        assert_eq!(answer.status, status, "{}", answer.json());
    }
    assert_eq!(stored_jobs(&encrypted.api.jobs()).await, []);
}

#[tokio::test]
async fn nothing_stays_of_an_encrypted_job_that_is_deleted() {
    let mut encrypted = Encrypted::start().await;
    encrypted.upload().await;
    encrypted.worker.run().await;
    let path = format!("/jobs/{}", encrypted.job_id);

    let deleted = encrypted
        .api
        .cloud("DELETE", &path, &cloud_user(&encrypted.user))
        .await;

    assert_eq!(deleted.status, 200, "{}", deleted.json());
    let sql = "SELECT job_id FROM job WHERE sealed_key IS NOT NULL";
    assert!(encrypted.api.db.fetch(sql, &[]).await.unwrap().is_empty());
    let settings = encrypted.worker.device().settings;
    for pool in [
        settings.job_upload_pool(),
        settings.preprocessed_job_pool(),
        settings.log_file_pool(),
    ] {
        let files = std::fs::read_dir(&pool).unwrap();
        assert_eq!(files.count(), 0, "{}", pool.display());
    }
}

#[tokio::test]
async fn an_encrypted_job_is_cancelled_with_what_the_cloud_says_where_nobody_gave_a_reason() {
    for reason in ["cancelled by its user", "cancelled by an administrator"] {
        let encrypted = Encrypted::start().await;
        encrypted.upload().await;
        let path = format!("/jobs/{}/cancel", encrypted.job_id);
        let from = cloud_user(&encrypted.user);

        let cancelled = encrypted
            .api
            .json(&path, &from, &json!({"reason": reason}))
            .await;

        assert_eq!(cancelled.status, 200, "{}", cancelled.json());
        let job = encrypted.get().await;
        assert_eq!(job.status, JobStatus::Cancelled);
        assert_eq!(job.cancellation_reason.as_deref(), Some(reason));
    }
}

#[tokio::test]
async fn a_worker_that_was_started_by_hand_leaves_encrypted_jobs_to_the_others() {
    let mut encrypted = Encrypted::start().await;
    encrypted
        .worker
        .set(|settings| settings.max_execution_queue_time = 60);
    encrypted.upload().await;
    set_updated_long_ago(&encrypted.api, &encrypted.job_id, 90).await;
    let pair = encrypted.worker.dispatcher.devices[0].job_keys.take();

    encrypted.worker.run().await;
    let left = encrypted.get().await;
    encrypted.worker.dispatcher.devices[0].job_keys = pair;
    encrypted.worker.run().await;

    assert_eq!(
        (left.status, left.stage),
        (JobStatus::Pending, Stage::PreProcQ)
    );
    assert_eq!(encrypted.get().await.status, JobStatus::Successful);
}
