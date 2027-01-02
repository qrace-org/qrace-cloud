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

//! The way of a job to its device, and of what it measured back.

use std::borrow::Cow;
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, TimeDelta, Utc};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::{OwnedMutexGuard, Semaphore};
use uuid::Uuid;

use crate::libs::crypto::{JobKey, JobPart};
use crate::services::accounts::{ClearCopies, OpenProject};
use crate::services::devices::{Asker, DeviceError, Links, Request, RunnerKey};
use crate::services::jobs::download::{self, Download};
use crate::services::jobs::error::JobError;
use crate::services::jobs::files::JobFiles;
use crate::services::jobs::job::{Data, Delivery, Job, JobShape, JobStatus, JobUpdate, Reason};
use crate::services::jobs::store::{Jobs, refuse_encrypted};

/// How often a device with a link is looked after.
const ROUND: Duration = Duration::from_secs(30);
/// How long a device may say nothing of a job before it is asked, as its word may have been lost. A job that was sent
/// does not arrive later than that.
const MAX_SILENCE: TimeDelta = TimeDelta::minutes(10);

/// How many files come from a device at once.
const MAX_DOWNLOADS: usize = 3;

/// The longest that a device tells of a job, in bytes: it has every shot of every circuit. An encrypted result of 256 MiB takes a third
/// more.
pub const MAX_UPDATE: usize = 342 * 1024 * 1024;

/// Takes the circuits of jobs to their devices, once, and fetches what they measured, which is done again if it breaks off.
#[derive(Debug)]
pub struct Courier {
    pub(super) jobs: Jobs,
    pub(super) files: JobFiles,
    pub(super) links: Arc<Links>,
    pub(super) copies: ClearCopies,
    /// By project, who writes its jobs anew.
    pub(super) conversions: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// By device.
    turns: Mutex<HashMap<String, Turns>>,
    /// The files that are on their way, by job, so that none comes twice at once.
    downloads: Arc<Mutex<Downloads>>,
    /// By project, how many links had been opened when its jobs were last looked at for keys that their runners do not open.
    looked_after: Mutex<HashMap<String, u64>>,
}

/// A download is empty until its device has begun to answer. Who holds its lock decides whether the device is asked.
type Downloads = HashMap<String, Arc<tokio::sync::Mutex<Option<Download>>>>;

/// What is done with a device at once. A large file on its way back holds up no job.
#[derive(Debug, Clone)]
struct Turns {
    /// One errand at a time, so that the jobs arrive in order.
    to_device: Arc<tokio::sync::Mutex<()>>,
    /// Of files that come back.
    back: Arc<Semaphore>,
}

impl Default for Turns {
    fn default() -> Self {
        Self {
            to_device: Arc::default(),
            back: Arc::new(Semaphore::new(MAX_DOWNLOADS)),
        }
    }
}

/// The answer to `POST /token`.
#[derive(Deserialize)]
struct TokenAnswer {
    /// Encrypted for the cloud.
    access_token: String,
}

impl Courier {
    /// A courier for these jobs, between their files and the links of the devices.
    #[must_use]
    pub fn new(jobs: Jobs, files: JobFiles, links: Arc<Links>) -> Self {
        Self {
            copies: ClearCopies::new(jobs.db().clone()),
            conversions: Mutex::default(),
            jobs,
            files,
            links,
            turns: Mutex::default(),
            downloads: Arc::default(),
            looked_after: Mutex::default(),
        }
    }

    /// Looks after a device for as long as this is awaited: while it has a link, which was opened at a time.
    pub async fn attend(&self, device: &str, opened_at: DateTime<Utc>) -> Infallible {
        let mut rounds = tokio::time::interval(ROUND);
        // What the device had yet to tell when its last link broke off may be lost, if its computer was stopped.
        let mut is_asked = false;
        loop {
            rounds.tick().await;
            let silent_since = match is_asked {
                true => Utc::now() - MAX_SILENCE,
                false => opened_at,
            };
            match self.do_round(device, silent_since).await {
                Ok(()) => is_asked = true,
                Err(error) => tracing::warn!("the jobs of {device} wait: {error}"),
            }
        }
    }

    /// Keeps the circuits of a job and delivers them, encrypted if the job has a key. If the answer of the device is lost, the job may be there, and the
    /// device is asked after it as soon as it can be. That is no error.
    ///
    /// # Errors
    ///
    /// Fails if the job has its circuits already, or if the device is not available or does not run such a job, which has
    /// then failed.
    pub async fn accept(
        &self,
        job: &Job,
        circuits: &[u8],
        shape: &JobShape,
        key: Option<&JobKey>,
    ) -> Result<(), JobError> {
        let _turn = self.take_turn(&job.device).await;
        let now = self.jobs.get(&job.id).await?;
        if now.delivery != Delivery::Awaited || now.status.has_ended() {
            let message = "the job has its circuits already, or has ended";
            return Err(JobError::Conflict(message.to_owned()));
        }
        let (circuits, shape) = match key {
            Some(key) => (
                Cow::Owned(key.seal_file(JobPart::Circuits, circuits)),
                &shape.seal(key),
            ),
            None => (Cow::Borrowed(circuits), shape),
        };
        self.jobs.set_shape(&job.id, shape, circuits.len()).await?;
        self.files
            .write_circuits(&job.id, &circuits, key.is_some())
            .await?;
        match self.deliver(job, &circuits, key).await {
            Err(error @ (JobError::Rejected(_) | JobError::Device(_))) => {
                let reason = Reason::quote(&error.to_string(), key);
                self.jobs.refuse(&job.id, reason).await?;
                Err(error)
            }
            other => other,
        }
    }

    /// The key of the runner of a device, which encrypted jobs need.
    ///
    /// # Errors
    ///
    /// Fails if the runner has told none.
    pub fn find_runner(&self, device: &str) -> Result<RunnerKey, JobError> {
        let runner = self.links.find_runner(device);
        runner.ok_or_else(|| refuse_encrypted(device))
    }

    /// Whether the runner of a job has restarted since it was given the key, so that it waits for another one.
    #[must_use]
    pub fn is_key_missing(&self, job: &Job) -> bool {
        let runner = self.links.find_runner(&job.device);
        !job.status.has_ended()
            && runner.is_some_and(|runner| !job.is_given_to(runner.public.as_str()))
    }

    /// Does, meanwhile, what waits until somebody opens an encrypted project: runners that have restarted get the keys of its jobs again,
    /// and its jobs from before it was encrypted are encrypted. Unless a runner has, this happens once.
    pub fn look_after(self: &Arc<Self>, project: &OpenProject) {
        let count = self.links.count_opened();
        if !project.is_encrypted()
            || lock(&self.looked_after).insert(project.id().to_owned(), count) == Some(count)
        {
            return;
        }
        let (courier, project) = (self.clone(), project.clone());
        tokio::spawn(async move {
            let given = courier.give_keys_now(&project).await;
            if let Err(error) = given.and(courier.encrypt_jobs(&project).await) {
                tracing::warn!(
                    "jobs of project {} are not as they should be: {error}",
                    project.id()
                );
                courier.look_again(project.id());
            }
        });
    }

    /// Has the next one who opens a project look after it.
    pub fn look_again(&self, project_id: &str) {
        lock(&self.looked_after).remove(project_id);
    }

    /// Begins to fetch the file of what a job measured, or joins whoever fetches it. It comes to its end even if nobody
    /// reads it. None if there is nothing to fetch: it is here already, or the device has none that can be kept.
    ///
    /// # Errors
    ///
    /// Fails if the device cannot be reached.
    pub async fn fetch_data(
        &self,
        device: &str,
        job_id: &str,
    ) -> Result<Option<Download>, JobError> {
        let mut download = self.hold_download(job_id).await;
        // One that broke off is fetched again.
        if download.as_ref().is_none_or(Download::is_broken) {
            *download = self.begin_download(device, job_id).await?;
        }
        if download.is_none() {
            lock(&self.downloads).remove(job_id);
        }
        Ok(download.clone())
    }

    /// Cancels a job for the one who asks.
    ///
    /// # Errors
    ///
    /// Fails if it has ended, or if the device has it and cannot be reached.
    pub async fn cancel(
        &self,
        job: &Job,
        asker: &Asker,
        reason: impl Into<Reason>,
    ) -> Result<(), JobError> {
        let reason = reason.into();
        let _turn = self.take_turn(&job.device).await;
        let job = self.jobs.get(&job.id).await?;
        if job.status.has_ended() {
            let message = format!("the job has ended: it is {}", job.status.name());
            return Err(JobError::Conflict(message));
        }
        if job.delivery.is_begun() {
            let request = Request::new("POST", format!("/jobs/{}/cancel", job.id)).with_json(
                &match &reason {
                    Reason::Plain(reason) => json!({"reason": reason}),
                    Reason::Sealed(reason) => json!({"sealed_reason": reason}),
                },
            );
            let answer = self.links.ask(&job.device, asker, request).await?;
            match answer.read_success().await {
                // It never came, or was lost there.
                Ok(_) | Err(DeviceError::Refused { status: 404, .. }) => {}
                // The device is yet to tell how.
                Err(DeviceError::Refused { status: 406, .. }) => {
                    return Err(JobError::Conflict("the job has ended".to_owned()));
                }
                Err(error) => return Err(error.into()),
            }
        }
        self.jobs.end(&job.id, JobStatus::Cancelled, reason).await
    }

    /// Deletes a job, its files, and what its device has of it.
    ///
    /// # Errors
    ///
    /// Fails if a device has it and it has not ended, as the time that it takes would be nobody's, if it may still arrive
    /// there, or if the device cannot be reached.
    pub async fn delete(&self, job: &Job, asker: &Asker) -> Result<(), JobError> {
        let _download = self.stop_download(&job.id).await;
        let _turn = self.take_turn(&job.device).await;
        let job = self.jobs.get(&job.id).await?;
        if job.delivery.is_begun() {
            if !job.status.has_ended() {
                return Err(JobError::Conflict(
                    "the job has not ended: cancel it first".to_owned(),
                ));
            }
            let request = Request::new("DELETE", format!("/jobs/{}", job.id));
            let answer = self.links.ask(&job.device, asker, request).await?;
            match answer.read_success().await {
                Err(DeviceError::Refused { status: 404, .. }) if may_arrive(&job) => {
                    return Err(JobError::Conflict(
                        "the job may be on its way to the device: delete it in ten minutes"
                            .to_owned(),
                    ));
                }
                Ok(_) | Err(DeviceError::Refused { status: 404, .. }) => {}
                Err(error) => return Err(error.into()),
            }
        }
        self.jobs.delete(&job.id).await?;
        lock(&self.downloads).remove(&job.id);
        self.copies.forget(&job.id, None).await?;
        self.copies.forget(&job.id, Some(&job.device)).await?;
        self.files.remove(&job.id).await
    }

    /// Drops what is in the jobs of encrypted projects that were deleted, which nobody opens any more.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be removed, and the next time tries again.
    pub async fn empty_closed(&self) -> Result<(), JobError> {
        for job_id in self.jobs.find_closed().await? {
            self.empty_job(&job_id).await?;
        }
        self.empty_clear().await
    }

    /// Deletes a job and its files here, whatever becomes of it at its device. One that is not there is forgotten already.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be removed, and the job is there then to try again.
    pub async fn forget(&self, job_id: &str) -> Result<(), JobError> {
        let job = match self.jobs.get(job_id).await {
            Err(JobError::NotFound(_)) => return Ok(()),
            job => job?,
        };
        // An errand on its way would write a file of it again, or name its user to the device.
        let _download = self.stop_download(job_id).await;
        let _turn = self.take_turn(&job.device).await;
        self.files.remove(job_id).await?;
        self.jobs.delete(job_id).await?;
        lock(&self.downloads).remove(job_id);
        Ok(self.copies.forget(job_id, None).await?)
    }

    /// Drops what is in a job here, with its files.
    pub(super) async fn empty_job(&self, job_id: &str) -> Result<(), JobError> {
        let job = match self.jobs.get(job_id).await {
            Err(JobError::NotFound(_)) => return Ok(()),
            job => job?,
        };
        let _download = self.stop_download(job_id).await;
        let _turn = self.take_turn(&job.device).await;
        self.files.remove(job_id).await?;
        self.jobs.empty(job_id).await?;
        lock(&self.downloads).remove(job_id);
        Ok(())
    }

    /// Asks a device after what it has been silent about since a time, fetches what it measured, and has it delete what it may not keep.
    async fn do_round(&self, device: &str, silent_since: DateTime<Utc>) -> Result<(), JobError> {
        let sent = self.jobs.find_sent(device).await?;
        let silent = self.jobs.find_silent(device, silent_since).await?;
        for job_id in sent.into_iter().chain(silent) {
            pass_over_refusal(&job_id, self.ask_after(device, &job_id).await)?;
        }
        for job_id in self.jobs.find_remote(device).await? {
            // One by one, so that people who wait for a file have the other turns.
            let fetched = async {
                match self.fetch_data(device, &job_id).await? {
                    Some(download) => Ok(download.wait().await?),
                    None => Ok(()),
                }
            };
            pass_over_refusal(&job_id, fetched.await)?;
        }
        self.delete_clear_copies(device).await
    }

    /// Asks a device for the file of what a job measured, and has it written from then on. None if there is nothing to fetch.
    async fn begin_download(
        &self,
        device: &str,
        job_id: &str,
    ) -> Result<Option<Download>, JobError> {
        let turn = self.get_turns(device).back.acquire_owned().await;
        let turn = turn.expect("nobody closes it");
        let job = self.jobs.get(job_id).await?;
        if job.data != Data::Remote {
            return Ok(None);
        }
        let (asker, token) = self.get_token(&job).await?;
        let request =
            Request::new("GET", format!("/logfiles/{job_id}")).with_header("authorization", token);
        let answer = self.links.ask(device, &asker, request).await?;
        match answer.status {
            200 => {}
            404 => {
                self.jobs.set_data(job_id, Data::Missing, 0).await?;
                return Ok(None);
            }
            _ => {
                answer.read_success().await?;
                return Err(DeviceError::Unreadable("it is no file".to_owned()).into());
            }
        }
        let length = answer.read_length()?;
        if length > self.files.max_data_bytes {
            tracing::warn!("the job {job_id} measured more than is kept");
            self.jobs.set_data(job_id, Data::Missing, 0).await?;
            return Ok(None);
        }
        let file = self.files.create_data(job_id, job.is_encrypted()).await?;
        let (mut writer, download) = download::start(file, length as u64).await?;

        let (jobs, files) = (self.jobs.clone(), self.files.clone());
        let (downloads, job_id) = (self.downloads.clone(), job_id.to_owned());
        // In a task of its own, so that it comes to its end even if the one who asked does not wait.
        tokio::spawn(async move {
            let _turn = turn;
            let kept = async {
                writer.write(answer).await?;
                files.keep_data(&job_id, job.is_encrypted()).await?;
                jobs.set_data(&job_id, Data::Kept, length).await
            };
            let kept = kept.await;
            if kept.is_ok() {
                // Whoever asks from now on gets the file that is kept.
                lock(&downloads).remove(&job_id);
            }
            if let Err(error) = &kept {
                tracing::warn!("the file of the job {job_id}: {error}");
                if let Err(error) = files.remove_data(&job_id).await {
                    tracing::warn!("the file of the job {job_id} is not removed: {error}");
                }
            }
            writer.finish(kept.is_ok());
        });
        Ok(Some(download))
    }

    /// Delivers the circuits of a job, in the turn of its device. An error of the device, or that the job is rejected,
    /// means that the device does not have it.
    async fn deliver(
        &self,
        job: &Job,
        circuits: &[u8],
        key: Option<&JobKey>,
    ) -> Result<(), JobError> {
        if let Err(error) = self.jobs.check_may_run(job).await {
            return Err(match error {
                JobError::Database(_) => error,
                error => JobError::Rejected(error.to_string().into()),
            });
        }
        let unavailable = || DeviceError::Unavailable(job.device.clone());
        let (asker, token) = self.get_token(job).await.map_err(|error| match error {
            JobError::Device(error) => {
                tracing::warn!("{} gives no token for {}: {error}", job.device, job.id);
                unavailable().into()
            }
            error => error,
        })?;
        // From here on the device may have it, whatever becomes of the answer.
        let (from, to) = (Delivery::Awaited, Delivery::Sent);
        if !self.jobs.set_delivery(&job.id, from, to).await? {
            return Err(JobError::Conflict("the job has ended".to_owned()));
        }
        let mut answer = self.send(job, circuits, key, &asker, &token).await?;
        if let Err(DeviceError::Refused { status: 412, .. }) = answer {
            // The runner has restarted just now, and has another key.
            answer = self.send(job, circuits, key, &asker, &token).await?;
        }
        match answer {
            // One of its id is there already.
            Ok(_) | Err(DeviceError::Refused { status: 409, .. }) => {
                let (from, to) = (Delivery::Sent, Delivery::Delivered);
                self.jobs.set_delivery(&job.id, from, to).await?;
                Ok(())
            }
            Err(DeviceError::Refused {
                status: 400 | 403 | 413 | 422,
                fault,
            }) => Err(JobError::Rejected(fault)),
            Err(error) if is_not_taken(&error) => {
                let error = describe(&error, key);
                tracing::warn!("{} did not take {}: {error}", job.device, job.id);
                Err(unavailable().into())
            }
            Err(error) => {
                let error = describe(&error, key);
                tracing::warn!(
                    "whether {} has {} is not known: {error}",
                    job.device,
                    job.id
                );
                // It was changed now, as it may have taken long to send and still arrive.
                self.jobs.set_delivery(&job.id, to, to).await?;
                Ok(())
            }
        }
    }

    /// Sends a job to its device, and gives what that answers.
    async fn send(
        &self,
        job: &Job,
        circuits: &[u8],
        key: Option<&JobKey>,
        asker: &Asker,
        token: &str,
    ) -> Result<Result<(), DeviceError>, JobError> {
        let content = match key {
            Some(key) => Cow::Owned(self.write_sealed(job, circuits, key).await?),
            None => Cow::Borrowed(circuits),
        };
        let request = write_form(&content).with_header("authorization", token.to_owned());
        Ok(match self.links.ask(&job.device, asker, request).await {
            Ok(answer) => answer.read_success().await.map(drop),
            Err(error) => Err(error),
        })
    }

    /// The file with the encrypted circuits of a job and its key, which only the runner that it may go to opens.
    async fn write_sealed(
        &self,
        job: &Job,
        circuits: &[u8],
        key: &JobKey,
    ) -> Result<Vec<u8>, JobError> {
        let (runner, sealed_key) = self.seal_for_runner(job, key)?;
        self.jobs.set_given(&job.id, &runner).await?;
        if let Some(project_id) = &job.project_id {
            // The runner may have restarted meanwhile, and the jobs of the project been looked at without this one.
            lock(&self.looked_after).remove(project_id);
        }
        let file = json!({
            "job_id": job.id,
            "sealed_key": sealed_key,
            "sealed_for": runner,
            "sealed_file": STANDARD.encode(circuits),
        });
        Ok(file.to_string().into_bytes())
    }

    /// Encrypts the key of a job for the runner of its device as it runs now, and gives its public key with it. Fails if that is not the
    /// runner that the job was made for.
    fn seal_for_runner(&self, job: &Job, key: &JobKey) -> Result<(String, String), JobError> {
        let refuse = |error: JobError| JobError::Rejected(error.to_string().into());
        let runner = self.find_runner(&job.device).map_err(refuse)?;
        if job.open_runner(key)? != runner.fingerprint {
            let reason = "the device has another computer since the job was made".to_owned();
            return Err(JobError::Rejected(reason.into()));
        }
        let sealed = key.seal_for(&runner.public);
        let sealed = sealed.map_err(|_| refuse(refuse_encrypted(&job.device)))?;
        Ok((runner.public.as_str().to_owned(), sealed))
    }

    async fn give_keys_now(&self, project: &OpenProject) -> Result<(), JobError> {
        let mut done = Ok(());
        for job in self.jobs.find_given(project.id()).await? {
            match self.give_key(&job, project).await {
                // Nothing changes that until the device has another link.
                Err(error @ JobError::Rejected(_)) => {
                    tracing::warn!("{} gets no key for the job {}: {error}", job.device, job.id);
                }
                // The other devices may be there all the same.
                Err(error) => done = Err(error),
                Ok(()) => {}
            }
        }
        done
    }

    /// Gives a runner the key of a job again, unless it has it or is not there.
    async fn give_key(&self, job: &Job, project: &OpenProject) -> Result<(), JobError> {
        if !self.is_key_missing(job) {
            return Ok(());
        }
        let _turn = self.take_turn(&job.device).await;
        let job = match self.jobs.get(&job.id).await {
            Err(JobError::NotFound(_)) => return Ok(()),
            job => job?,
        };
        let (Some(key), Some(user_id)) = (job.open_key(project)?, &job.user_id) else {
            return Ok(());
        };
        if !self.is_key_missing(&job) {
            return Ok(());
        }
        let (runner, sealed_key) = self.seal_for_runner(&job, &key)?;
        let request = Request::new("PUT", format!("/jobs/{}/key", job.id))
            .with_json(&json!({"sealed_key": sealed_key, "sealed_for": runner}));
        let asker = Asker {
            user_id: user_id.clone(),
            ..Asker::default()
        };
        let answer = self.links.ask(&job.device, &asker, request).await?;
        match answer.read_success().await {
            // It never came, or has ended: the device is asked after it in time.
            Ok(_)
            | Err(DeviceError::Refused {
                status: 404 | 409, ..
            }) => self.jobs.set_given(&job.id, &runner).await,
            Err(error) => Err(error.into()),
        }
    }

    /// Asks a device how a job goes that it has said nothing of, or none at all.
    async fn ask_after(&self, device: &str, job_id: &str) -> Result<(), JobError> {
        let _turn = self.take_turn(device).await;
        if let Some(update) = self.read_update(device, job_id).await? {
            return self.jobs.apply(device, &update).await;
        }
        let job = self.jobs.get(job_id).await?;
        match job.delivery {
            Delivery::Sent if may_arrive(&job) => Ok(()),
            // Not sent again: the device may have run it and deleted it since.
            Delivery::Sent => {
                self.jobs
                    .refuse(job_id, "it did not reach the device")
                    .await
            }
            _ => {
                let reason = "the device has lost it";
                self.jobs.end(job_id, JobStatus::Failed, reason).await
            }
        }
    }

    /// Reads how a job goes from its device, if it has the job.
    async fn read_update(&self, device: &str, job_id: &str) -> Result<Option<JobUpdate>, JobError> {
        let asker = Asker {
            is_admin: true,
            ..Asker::default()
        };
        let request = Request::new("GET", format!("/jobs/{job_id}"));
        let answer = self.links.ask(device, &asker, request).await?;
        let answer = answer.with_max_length(MAX_UPDATE);
        match answer.read_json::<JobUpdate>().await {
            Ok(update) => Ok(Some(update)),
            Err(DeviceError::Refused { status: 404, .. }) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Gets the token of the runner itself for a job, which some of its answers need, and the user that it is for.
    async fn get_token(&self, job: &Job) -> Result<(Asker, String), JobError> {
        let Some(user_id) = &job.user_id else {
            return Err(JobError::NotFound("user"));
        };
        let asker = Asker {
            user_id: user_id.clone(),
            ..Asker::default()
        };
        let claims = json!({
            "job_id": job.id,
            "user_id": user_id,
            "is_pulse_allowed": job.is_pulse_allowed,
            "project_id": job.project_id,
        });
        let token_request = Request::new("POST", "/token").with_json(&claims);
        let answer = self.links.ask(&job.device, &asker, token_request).await?;
        let answer: TokenAnswer = answer.read_json().await?;
        let token = self.links.key().decrypt(&answer.access_token);
        let token = token.ok_or_else(|| {
            DeviceError::Unreadable("its token is not encrypted for this cloud".to_owned())
        })?;
        Ok((asker, format!("Bearer {token}")))
    }

    /// Waits for one's turn with a device, and holds it until what this gives is dropped.
    pub(super) async fn take_turn(&self, device: &str) -> OwnedMutexGuard<()> {
        self.get_turns(device).to_device.lock_owned().await
    }

    /// Waits until nobody else decides about the download of a job, and holds it until what this gives is dropped.
    async fn hold_download(&self, job_id: &str) -> OwnedMutexGuard<Option<Download>> {
        let download = {
            let mut downloads = lock(&self.downloads);
            downloads.entry(job_id.to_owned()).or_default().clone()
        };
        download.lock_owned().await
    }

    /// Waits until the file of a job comes no more, and lets it not begin again until what this gives is dropped.
    pub(super) async fn stop_download(&self, job_id: &str) -> OwnedMutexGuard<Option<Download>> {
        let download = self.hold_download(job_id).await;
        if let Some(download) = download.as_ref() {
            // However it ends.
            let _ = download.clone().wait().await;
        }
        download
    }

    fn get_turns(&self, device: &str) -> Turns {
        lock(&self.turns)
            .entry(device.to_owned())
            .or_default()
            .clone()
    }
}

/// What a lock guards.
pub(super) fn lock<T>(guarded: &Mutex<T>) -> MutexGuard<'_, T> {
    guarded.lock().expect("no holder of the lock panics")
}

/// Whether a job that was sent to its device, which does not know of it, may still arrive there.
pub(super) fn may_arrive(job: &Job) -> bool {
    job.delivery == Delivery::Sent && Utc::now() - job.updated_at < MAX_SILENCE
}

/// What the log says of an error of a device, which may quote the circuits of a job that has a key.
fn describe(error: &DeviceError, key: Option<&JobKey>) -> String {
    match error {
        DeviceError::Refused { status, .. } if key.is_some() => format!("it answered {status}"),
        error => error.to_string(),
    }
}

/// Whether an error says that a device has not taken what was sent to it. A device with a fault of its own may have.
fn is_not_taken(error: &DeviceError) -> bool {
    match error {
        DeviceError::Unavailable(_) => true,
        DeviceError::Refused { status, .. } => *status != 500,
        _ => false,
    }
}

/// Goes on with the next job after one that may alone be at fault. An error of the link or the database concerns them all.
fn pass_over_refusal(job_id: &str, done: Result<(), JobError>) -> Result<(), JobError> {
    match done {
        Err(
            error @ (JobError::Rejected(_)
            | JobError::NotFound(_)
            | JobError::Conflict(_)
            | JobError::File(_)
            | JobError::Device(
                DeviceError::Refused { .. } | DeviceError::Unreadable(_) | DeviceError::Silent,
            )),
        ) => {
            tracing::warn!("the job {job_id}: {error}");
            Ok(())
        }
        other => other,
    }
}

/// The request that a program sends a runner itself, with its file in a form.
fn write_form(content: &[u8]) -> Request {
    let boundary = format!("qrace-{}", Uuid::new_v4());
    let head = format!(
        "--{boundary}\r\ncontent-disposition: form-data; name=\"upload_file\"; filename=\"job.json\"\r\n\
         content-type: application/json\r\n\r\n"
    );
    let end = format!("\r\n--{boundary}--\r\n");
    let mut request = Request::new("POST", "/jobs").with_header(
        "content-type",
        format!("multipart/form-data; boundary={boundary}"),
    );
    request.body = [head.as_bytes(), content, end.as_bytes()].concat();
    request
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_that_a_device_is_silent_about_holds_up_no_other() {
        let after = |error| pass_over_refusal("a", Err(JobError::Device(error)));

        assert!(after(DeviceError::Silent).is_ok());
        assert!(after(DeviceError::Lost).is_err());
    }
}
