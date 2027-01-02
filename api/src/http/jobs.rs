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

//! Jobs, for the people who send them.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use utoipa::{IntoParams, ToSchema};

use super::body::{Body, check_length};
use super::caller::SignedIn;
use super::encryption::explain_locked;
use super::page::{Page, Part};
use super::{API_PATH, Shared};
use crate::error::{ApiError, ErrorBody};
use crate::libs::crypto::JobKey;
use crate::services::accounts::{OpenProject, Project};
use crate::services::devices::{Asker, Fault, Request, RunnerKey};
use crate::services::jobs;
use crate::services::jobs::{
    Data, Delivery, JobError, JobFilter, JobResult, JobSource, JobStatus, NewJob, Reason,
    Timestamps, find_faults,
};

const MAX_TEXT: usize = 200;
const NOT_A_MEMBER: &str = "the job is encrypted, and only the members of its project can open it";

/// Circuits to run on a device, and what they measured.
#[derive(Debug, Serialize, ToSchema)]
pub struct Job {
    job_id: String,
    /// The name of the device.
    device: String,
    /// The name of the real device, if that is its digital twin.
    #[serde(skip_serializing_if = "Option::is_none")]
    twin_of: Option<String>,
    /// Left out once the project is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    project_id: Option<String>,
    /// Left out once the user is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    calibration_date: Option<String>,
    /// The name of its first circuit, once the circuits are there.
    #[serde(skip_serializing_if = "Option::is_none")]
    circuit_name: Option<String>,
    /// How many circuits it has, once they are there.
    #[serde(skip_serializing_if = "Option::is_none")]
    circuit_count: Option<i64>,
    /// How often each circuit is run.
    #[serde(skip_serializing_if = "Option::is_none")]
    shots: Option<i64>,
    /// The file of the project that it ran. Left out if its circuits are from elsewhere, or once that is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<JobSource>,
    /// Whether what is in it is stored in a form that only the members of its project open.
    is_encrypted: bool,
    /// Why one cannot open it, so that its name, what it measured and the reasons that quote it are missing. Left out if one can.
    #[serde(skip_serializing_if = "Option::is_none")]
    locked_reason: Option<String>,
    /// Whether it waits until somebody who can open its project is there, as the runner of its device has restarted.
    is_waiting_for_key: bool,
    status: JobStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    failure_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cancellation_reason: Option<String>,
    /// What it measured, once it has. A list leaves it out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<JobResult>)]
    result: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    timestamps: Option<Timestamps>,
    /// The time that it took of its project, once that is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    qpu_seconds: Option<f64>,
    /// Where the file of its circuits is, once they are there.
    #[serde(skip_serializing_if = "Option::is_none")]
    circuits_url: Option<String>,
    /// Where the file of all that it measured is, once there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    download_url: Option<String>,
    created_at: DateTime<Utc>,
    /// When its device last told of it.
    updated_at: DateTime<Utc>,
}

/// A job to be.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewJobBody {
    /// The name of the device.
    device: String,
    /// The `last_calibrated` of the calibration that its circuits were made for.
    calibration_date: Option<String>,
    /// The project whose time it takes. A token that is for a project says it already.
    project_id: Option<String>,
    /// The version of a file in the project that is to be run. Its circuits are sent all the same.
    file_version_id: Option<String>,
}

/// When a job is likely to start.
#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct JobEstimate {
    /// By the jobs and the bookings before it. None if it does not wait, or while its device is being calibrated.
    starts_at: Option<DateTime<Utc>>,
}

/// A job that waits for its circuits.
// Without `Debug`, so that its token is never logged.
#[derive(Serialize, ToSchema)]
pub struct CreatedJob {
    job_id: String,
    /// Where to send the file with its circuits.
    upload_url: String,
    /// The token that is for this job alone: it sends the circuits, cancels the job and gets its data. It is shown once.
    access_token: String,
}

/// Circuits that are to be checked.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckBody {
    /// The project that a job of them would be for. A token that is for a project says it already.
    project_id: Option<String>,
    /// The `params` of the file that a job of them would have: `{"circuits": [{"name": "…", "qasm": "…"}], "shots": 1024}`
    #[schema(value_type = Object)]
    params: Box<RawValue>,
}

/// What is wrong with circuits.
#[derive(Debug, Serialize, ToSchema)]
pub struct Faults {
    faults: Vec<Fault>,
}

/// Why a job is cancelled.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Cancellation {
    reason: Option<String>,
}

/// Shows jobs to the one who asks, and opens each of their projects once.
pub struct JobViewer<'a> {
    shared: &'a Shared,
    signed_in: &'a SignedIn,
    /// The encrypted ones by their ids, or why one cannot open them.
    projects: HashMap<String, Result<OpenProject, String>>,
}

/// Which jobs to list.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Which {
    /// The name of a device.
    device: Option<String>,
    #[param(inline)]
    status: Option<JobStatus>,
    /// The id of a project.
    project_id: Option<String>,
    /// The jobs of all, for administrators, and not only one's own. Those of others come without what is in them.
    #[serde(default)]
    all: bool,
}

impl Shared {
    /// A job as its user sees it, with the reason if they cannot open it.
    fn show(&self, job: jobs::Job, locked_reason: Option<String>) -> Job {
        let reason_if = |status| job.reason.clone().filter(|_| job.status == status);
        let has_data = matches!(job.data, Data::Remote | Data::Kept);
        let has_circuits = job.delivery != Delivery::Awaited;
        Job {
            is_encrypted: job.is_encrypted(),
            locked_reason,
            is_waiting_for_key: self.courier.is_key_missing(&job),
            circuits_url: has_circuits.then(|| self.get_url(&format!("/jobs/{}/circuits", job.id))),
            download_url: has_data.then(|| self.get_url(&format!("/jobs/{}/data", job.id))),
            failure_reason: reason_if(JobStatus::Failed),
            cancellation_reason: reason_if(JobStatus::Cancelled),
            job_id: job.id,
            device: job.device,
            twin_of: job.twin_of,
            project_id: job.project_id,
            user_id: job.user_id,
            calibration_date: job.calibration_date,
            circuit_name: job.shape.circuit_name,
            circuit_count: job.shape.circuit_count,
            shots: job.shape.shots,
            source: job.source,
            status: job.status,
            result: job.result,
            timestamps: job.timestamps,
            qpu_seconds: job.qpu_seconds,
            created_at: job.created_at,
            updated_at: job.updated_at,
        }
    }

    /// The whole address of a path of the API.
    fn get_url(&self, path: &str) -> String {
        let url = self.config.server.url.as_str().trim_end_matches('/');
        format!("{url}{API_PATH}{path}")
    }

    /// Opens the key of a job. None if it is not encrypted.
    pub async fn open_job_key(
        &self,
        signed_in: &SignedIn,
        job: &jobs::Job,
    ) -> Result<Option<JobKey>, ApiError> {
        if !job.is_encrypted() {
            return Ok(None);
        }
        let project_id = job.project_id.as_deref().ok_or(JobError::Gone)?;
        let project = self.open_project_of_job(signed_in, project_id).await?;
        Ok(job.open_key(&project)?)
    }

    /// Opens the project of a job. The user may have left it since.
    async fn open_project_of_job(
        &self,
        signed_in: &SignedIn,
        project_id: &str,
    ) -> Result<OpenProject, ApiError> {
        match self.open_project_of_jobs(signed_in, project_id).await {
            Err(ApiError::NotFound(_)) => Err(ApiError::Locked(NOT_A_MEMBER)),
            opened => opened,
        }
    }

    /// Opens the key of a job for whoever shows the job's own token, as long as its user is a member of the project. None if it
    /// is not encrypted.
    pub async fn open_job_key_with_token(
        &self,
        job: &jobs::Job,
        token: &str,
    ) -> Result<Option<JobKey>, ApiError> {
        let Some(key) = job.open_key_with_token(token)? else {
            return Ok(None);
        };
        let (Some(project_id), Some(user_id)) = (&job.project_id, &job.user_id) else {
            return Err(ApiError::Locked(NOT_A_MEMBER));
        };
        match self.projects.is_member(project_id, user_id).await? {
            true => Ok(Some(key)),
            false => Err(ApiError::Locked(NOT_A_MEMBER)),
        }
    }

    /// Opens the project of a job that is to be. If it is encrypted, this finds the runner that the circuits are for, and fails unless
    /// it is the one that the members know.
    async fn open_project_to_run(
        &self,
        signed_in: &SignedIn,
        project_id: &str,
        device: &str,
    ) -> Result<(OpenProject, Option<RunnerKey>), ApiError> {
        let project = self.open_project_of_jobs(signed_in, project_id).await?;
        if !project.is_encrypted() {
            return Ok((project, None));
        }
        let runner = self.courier.find_runner(device)?;
        self.project_keys
            .check_runner(&project, device, &runner.fingerprint)
            .await?;
        Ok((project, Some(runner)))
    }

    /// Finds a job of a user's own, with all that is in it. A token that is for a project finds only jobs of that project.
    pub async fn find_job(&self, signed_in: &SignedIn, id: &str) -> Result<jobs::Job, ApiError> {
        let job = self.find_job_to_manage(signed_in, id).await?;
        if !is_own(signed_in, &job) {
            return Err(ApiError::Forbidden(
                "only the one whose job it is may do that".to_owned(),
            ));
        }
        Ok(job)
    }

    /// Finds a job that a user may follow and cancel: their own, and any for an administrator.
    async fn find_job_to_manage(
        &self,
        signed_in: &SignedIn,
        id: &str,
    ) -> Result<jobs::Job, ApiError> {
        let job = self.jobs.get(id).await?;
        if is_own(signed_in, &job) || signed_in.acts_as_admin() {
            Ok(job)
        } else {
            Err(ApiError::NotFound("such job"))
        }
    }

    /// Finds the project whose time a job takes: the one that the user's token is for, or else the one they name. Fails unless
    /// they may run jobs for it, and the device is available.
    async fn find_project_to_run(
        &self,
        signed_in: &SignedIn,
        named_id: Option<&str>,
        device: &str,
    ) -> Result<Project, ApiError> {
        let id = match (signed_in.project_id.as_deref(), named_id) {
            (Some(own), Some(named)) if own != named => {
                let message = "this token is for the jobs of another project";
                return Err(ApiError::Forbidden(message.to_owned()));
            }
            (Some(id), _) | (None, Some(id)) => id,
            (None, None) => {
                let message =
                    "a job needs a project: name one, or ask with a token that is for one";
                return Err(ApiError::Invalid(message.to_owned()));
            }
        };
        let project = self.projects.get_to_run(&signed_in.user.id, id).await?;
        let is_linked = |name: &str| self.links.is_open(name);
        self.devices.get_available(device, is_linked).await?;
        Ok(project)
    }
}

impl<'a> JobViewer<'a> {
    pub fn new(shared: &'a Shared, signed_in: &'a SignedIn) -> Self {
        Self {
            shared,
            signed_in,
            projects: HashMap::new(),
        }
    }

    /// A job as the one who asks may see it: whole if it is their own and opens, and for an administrator as they see that of
    /// another.
    pub async fn show(&mut self, mut job: jobs::Job) -> Result<Job, ApiError> {
        if !is_own(self.signed_in, &job) {
            return Ok(show_outside(job));
        }
        let locked_reason = match self.open(&mut job).await {
            Ok(()) => None,
            Err(error) => Some(explain_locked(error)?),
        };
        Ok(self.shared.show(job, locked_reason))
    }

    /// Opens what is encrypted of a job.
    async fn open(&mut self, job: &mut jobs::Job) -> Result<(), ApiError> {
        if !job.is_encrypted() {
            return Ok(());
        }
        let project_id = job.project_id.clone().ok_or(JobError::Gone)?;
        let project = match self.projects.entry(project_id) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(unknown) => {
                let opened = self
                    .shared
                    .open_project_of_job(self.signed_in, unknown.key())
                    .await;
                let opened = match opened {
                    Ok(project) => Ok(project),
                    Err(error) => Err(explain_locked(error)?),
                };
                unknown.insert(opened)
            }
        };
        match project {
            Ok(project) => {
                let key = job.open_key(project)?;
                Ok(key.map_or(Ok(()), |key| job.open(&key))?)
            }
            Err(reason) => Err(ApiError::Gone(reason.clone())),
        }
    }
}

/// Lists one's jobs, the newest first, without what they measured.
#[utoipa::path(
    get,
    path = "/jobs",
    tag = "jobs",
    params(Which, Part),
    responses((status = 200, body = Page<Job>), (status = 401, body = ErrorBody))
)]
pub async fn list_jobs(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Query(which): Query<Which>,
    part: Part,
) -> Result<Json<Page<Job>>, ApiError> {
    if which.all && !signed_in.acts_as_admin() {
        return Err(ApiError::Forbidden(
            "only an administrator may list the jobs of all".to_owned(),
        ));
    }
    let project_id = signed_in.project_id.as_ref().or(which.project_id.as_ref());
    let filter = JobFilter {
        user_id: (!which.all).then_some(signed_in.user.id.as_str()),
        project_id: project_id.map(String::as_str),
        device: which.device.as_deref(),
        status: which.status,
    };
    let jobs = shared.jobs.list(&filter, part.skip, part.limit).await?;
    let mut viewer = JobViewer::new(&shared, &signed_in);
    let mut data = Vec::with_capacity(jobs.len());
    for job in jobs {
        data.push(viewer.show(job).await?);
    }
    Ok(Json(part.hold::<Job, Job>(data)))
}

/// Creates a job, whose circuits are to be sent to the address that is given for it.
///
/// It takes its time from the project that the token is for, or that the body names. A device that is not online takes none. If the
/// project is encrypted, one has to be able to open it, and a device with another computer than before is refused until a member has
/// accepted it.
#[utoipa::path(
    post,
    path = "/jobs",
    tag = "jobs",
    request_body = NewJobBody,
    responses(
        (status = 201, body = CreatedJob),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 423, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn create_job(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Body(new): Body<NewJobBody>,
) -> Result<(StatusCode, Json<CreatedJob>), ApiError> {
    if let Some(date) = &new.calibration_date {
        check_length("calibration_date", date, MAX_TEXT)?;
    }
    let project = shared
        .find_project_to_run(&signed_in, new.project_id.as_deref(), &new.device)
        .await?;
    let source = match &new.file_version_id {
        Some(version_id) => Some(JobSource {
            file_id: shared.files.find_file_of(&project.id, version_id).await?,
            version_id: version_id.clone(),
        }),
        None => None,
    };
    let (open, runner) = shared
        .open_project_to_run(&signed_in, &project.id, &new.device)
        .await?;
    let is_linked = |name: &str| shared.links.is_open(name);
    let device = shared.devices.get(&new.device, is_linked).await?;
    let new = NewJob {
        device: &new.device,
        twin_of: device.properties.twin_of.as_deref(),
        runner: runner.as_ref(),
        project: &open,
        user_id: &signed_in.user.id,
        calibration_date: new.calibration_date.as_deref(),
        is_pulse_allowed: project.is_pulse_allowed,
        source,
    };
    let limits = &shared.config.limits;
    let max_open = limits.open_jobs_per_project.into();
    let max_bytes = limits.max_project_bytes;
    let (job, access_token) = shared.jobs.create(&new, max_open, max_bytes).await?;
    let created = CreatedJob {
        job_id: job.id,
        upload_url: shared.get_url("/uploads"),
        access_token,
    };
    Ok((StatusCode::CREATED, Json(created)))
}

/// Finds what is wrong with circuits, before there is a job of them. It takes no time from the project.
///
/// `faults` is empty if the device would take them. If not, it has the first fault of each circuit, or what is wrong with them
/// together, and tells of ten circuits at most. A user has one check at a time, of at most 1 MiB.
#[utoipa::path(
    post,
    path = "/devices/{name}/check",
    tag = "jobs",
    params(("name" = String, Path, description = "The name of the device")),
    request_body = CheckBody,
    responses(
        (status = 200, body = Faults),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 413, body = ErrorBody),
        (status = 423, body = ErrorBody),
        (status = 429, body = ErrorBody),
        (status = 502, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn check_circuits(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Path(name): Path<String>,
    Body(check): Body<CheckBody>,
) -> Result<Json<Faults>, ApiError> {
    // In a task of its own, so that one who hangs up has no other check while the device makes this one.
    let check = tokio::spawn(check_in_turn(shared, signed_in, name, check));
    check.await.expect("a check does not panic").map(Json)
}

/// Gets a job, with what it measured.
///
/// An administrator gets the job of another too, without its name, what it ran and measured, and why it failed.
#[utoipa::path(
    get,
    path = "/jobs/{id}",
    tag = "jobs",
    params(("id" = String, Path)),
    responses((status = 200, body = Job), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody))
)]
pub async fn get_job(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Path(id): Path<String>,
) -> Result<Json<Job>, ApiError> {
    let job = shared.find_job_to_manage(&signed_in, &id).await?;
    let mut viewer = JobViewer::new(&shared, &signed_in);
    Ok(Json(viewer.show(job).await?))
}

/// Estimates when a job that waits is going to start, by asking its device.
#[utoipa::path(
    get,
    path = "/jobs/{id}/estimate",
    tag = "jobs",
    params(("id" = String, Path)),
    responses(
        (status = 200, body = JobEstimate),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn estimate_job(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Path(id): Path<String>,
) -> Result<Json<JobEstimate>, ApiError> {
    let job = shared.find_job_to_manage(&signed_in, &id).await?;
    if job.status != JobStatus::Pending || job.delivery != Delivery::Delivered {
        return Ok(Json(JobEstimate::default()));
    }
    let request = Request::new("GET", format!("/jobs/{}/estimate", job.id));
    let answer = shared.ask_device(&job.device, &signed_in, request).await?;
    Ok(Json(answer.read_json().await?))
}

/// Cancels a job that has not ended. An administrator may cancel that of another.
///
/// The reason is encrypted if the job is, so that only who can open the job gives one.
#[utoipa::path(
    post,
    path = "/jobs/{id}/cancel",
    tag = "jobs",
    params(("id" = String, Path)),
    request_body = Cancellation,
    responses(
        (status = 200, body = Job),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 423, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn cancel_job(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Path(id): Path<String>,
    Body(cancellation): Body<Cancellation>,
) -> Result<Json<Job>, ApiError> {
    let job = shared.find_job_to_manage(&signed_in, &id).await?;
    let key = if cancellation.reason.is_some() {
        match shared.open_job_key(&signed_in, &job).await {
            Err(ApiError::Locked(_) | ApiError::Gone(_)) => {
                let message =
                    "the job is encrypted: cancel it without a reason, or open its project first";
                return Err(ApiError::Locked(message));
            }
            key => key?,
        }
    } else {
        None
    };
    let job = cancel(
        &shared,
        &job,
        &signed_in.to_asker(),
        cancellation,
        key.as_ref(),
    )
    .await?;
    let mut viewer = JobViewer::new(&shared, &signed_in);
    Ok(Json(viewer.show(job).await?))
}

/// Deletes a job, with what it measured, here and at the device. One that the device has not begun or has ended.
#[utoipa::path(
    delete,
    path = "/jobs/{id}",
    tag = "jobs",
    params(("id" = String, Path)),
    responses(
        (status = 204, description = "Deleted"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn delete_job(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let job = shared.find_job(&signed_in, &id).await?;
    shared.courier.delete(&job, &signed_in.to_asker()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Cancels a job for the one who asks, and gives it as it is then. If it is encrypted, a reason needs its key.
pub async fn cancel(
    shared: &Shared,
    job: &jobs::Job,
    asker: &Asker,
    cancellation: Cancellation,
    key: Option<&JobKey>,
) -> Result<jobs::Job, ApiError> {
    if let Some(reason) = &cancellation.reason {
        check_length("reason", reason, MAX_TEXT)?;
    }
    // The runner takes these two in the clear also for an encrypted job.
    let default_reason = if job.user_id.as_ref() == Some(&asker.user_id) {
        "cancelled by its user"
    } else {
        "cancelled by an administrator"
    };
    let reason = match &cancellation.reason {
        Some(reason) => Reason::quote(reason, key),
        None => default_reason.into(),
    };
    shared.courier.cancel(job, asker, reason).await?;
    Ok(shared.jobs.get(&job.id).await?)
}

/// Whether a job is a user's own. To a token that is for a project, only jobs of that project are.
fn is_own(signed_in: &SignedIn, job: &jobs::Job) -> bool {
    let is_of_project = match &signed_in.project_id {
        Some(project_id) => job.project_id.as_ref() == Some(project_id),
        None => true,
    };
    is_of_project && job.user_id.as_ref() == Some(&signed_in.user.id)
}

/// The job of another as an administrator sees it: what running the service takes, and nothing of what is in it.
// Each field is named, so that a new one is hidden until someone decides that it may be seen.
// Blessed is he whose disobedience is forgiven, whose sin is covered. (Psalm 32:1)
fn show_outside(job: jobs::Job) -> Job {
    Job {
        is_encrypted: job.is_encrypted(),
        locked_reason: None,
        is_waiting_for_key: false,
        job_id: job.id,
        device: job.device,
        twin_of: job.twin_of,
        project_id: job.project_id,
        user_id: job.user_id,
        calibration_date: None,
        circuit_name: None,
        circuit_count: job.shape.circuit_count,
        shots: job.shape.shots,
        source: None,
        status: job.status,
        failure_reason: None,
        cancellation_reason: None,
        result: None,
        timestamps: job.timestamps,
        qpu_seconds: job.qpu_seconds,
        circuits_url: None,
        download_url: None,
        created_at: job.created_at,
        updated_at: job.updated_at,
    }
}

/// Has a device check circuits, unless it does so for the user already.
async fn check_in_turn(
    shared: Arc<Shared>,
    signed_in: SignedIn,
    name: String,
    check: CheckBody,
) -> Result<Faults, ApiError> {
    let _turn = shared
        .checks
        .take(&signed_in.user.id)
        .ok_or(ApiError::TooMany(Duration::ZERO))?;
    let project = shared
        .find_project_to_run(&signed_in, check.project_id.as_deref(), &name)
        .await?;
    // The circuits are not stored, but go to the computer of the device all the same.
    shared
        .open_project_to_run(&signed_in, &project.id, &name)
        .await?;
    let asker = signed_in.to_asker();
    let is_pulse_allowed = project.is_pulse_allowed;
    let faults = find_faults(
        &shared.links,
        &name,
        &asker,
        &check.params,
        is_pulse_allowed,
    );
    Ok(Faults {
        faults: faults.await?,
    })
}
