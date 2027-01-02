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

//! The jobs: their upload, status, cancellation and removal

use std::borrow::Cow;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::Utc;
use serde::Serialize;

use crate::http::device::Device;
use crate::http::middleware::auth::{
    Caller, check_online, decode_token_claims, get_accessible_job, is_from_client,
    read_bearer_token, verify_caller, verify_client, verify_cloud_user, verify_job_claims,
};
use crate::http::reply::{
    ApiError, Reply, bad_request, forbidden, model, precondition_failed, success, too_many_requests,
};
use crate::http::request::Request;
use crate::http::request::body::{self, Fields, Query};
use crate::http::request::multipart::{FormValue, read_form};
use crate::http::router::{Route, routes};
use crate::http::routes::users::get_or_create_user;
use crate::http::server::Api;
use crate::libs::circuits::{UploadError, check_upload, find_faults};
use crate::libs::config::datetime::format_utc;
use crate::libs::config::pyjson::to_model_json;
use crate::libs::crypto::{JobKey, JobPart, KeyPair};
use crate::libs::validation::json::{self, Dialect, Json};
use crate::libs::validation::values::{Detail, to_bool, to_int, to_str};
use crate::services::access::Claims;
use crate::services::access::clients::Client;
use crate::services::jobs::actions::{self, Upload};
use crate::services::jobs::upkeep::get_max_idle_time;
use crate::services::jobs::{
    Agenda, CheckFile, Job, JobFile, JobStatus, Reason, SealedJobFile, SealedKey,
};
use crate::services::recalibration;

/// What the cloud says itself where nobody gave a reason to cancel a job, which quotes nothing of an encrypted one
const CLOUD_REASONS: [&str; 2] = ["cancelled by its user", "cancelled by an administrator"];

pub(super) const ROUTES: &[Route] = routes![
    POST "/jobs" => submit_job(api, device, request),
    POST "/jobs/check" => check_job(api, device, request),
    GET "/jobs/{job_id}" => view_job(device, request, job_id),
    GET "/jobs/{job_id}/estimate" => view_estimate(device, request, job_id),
    PUT "/jobs/{job_id}/key" => replace_key(device, request, job_id),
    POST "/jobs/{job_id}/cancel" => cancel_job(device, request, job_id),
    DELETE "/jobs/{job_id}" => remove_job(device, request, job_id),
    GET "/jobs" => view_jobs(device, request),
];

const PAGE_SIZE: i64 = 100;
const MAX_PAGE_SIZE: i64 = 1000;
const STATUSES: &str = "'pending', 'executing', 'failed', 'successful' or 'cancelled'";

/// A page of the user's jobs
#[derive(Serialize)]
struct Jobs {
    skip: i64,
    limit: i64,
    data: Vec<Json>,
}

/// When a job is likely to run
#[derive(Serialize)]
struct Estimate {
    /// none if the job does not wait, or the device is being recalibrated, which ends nobody knows when
    starts_at: Option<String>,
}

/// What an upload of the circuits would be refused for
#[derive(Serialize)]
struct Faults {
    faults: Vec<Fault>,
}

/// One thing wrong with the circuits, and where in them it is as far as that is known
#[derive(Serialize)]
struct Fault {
    message: String,
    circuit_index: Option<usize>,
    line: Option<u32>,
    column: Option<u32>,
}

/// The file of a job that is uploaded
struct ReceivedFile<'r> {
    job: JobFile,
    /// what the upload pool keeps of it
    kept: Cow<'r, [u8]>,
    /// the job's key, if it is of an encrypted project
    key: Option<SealedKey>,
}

/// Why a job is to be cancelled, as it is asked for
#[derive(Default)]
struct Cancellation {
    reason: Option<String>,
    sealed_reason: Option<String>,
}

/// Queues the job of an uploaded file
async fn submit_job(api: &Api, device: &Device, request: &Request) -> Result<Reply, ApiError> {
    let client = find_client(device, request).await?;
    let upload = read_form(request)?.take("upload_file");
    check_online(device).await?;
    let content = read_file_content(upload)?;
    let ReceivedFile {
        job: job_file,
        kept,
        key,
    } = read_received(device, &content)?;
    let claims = match client {
        Some(client) => get_client_claims(device, client, &job_file.job_id).await?,
        None => get_cloud_claims(device, request, &job_file.job_id).await?,
    };
    let is_booking_excluded = read_force_normal_queue(request)?;
    actions::check_new(&device.jobs, &claims.job_id).await?;
    let upload = Upload {
        job_id: claims.job_id,
        user_id: claims.user_id,
        content: &kept,
        key,
        estimated_duration: job_file.get_min_duration(),
        project_id: claims.project_id,
        is_booking_excluded,
    };
    let is_encrypted = upload.key.is_some();
    check_circuits(api, device, job_file, claims.is_pulse_allowed, is_encrypted).await?;
    let job = queue_job(device, upload).await?;
    model(&job)
}

/// Finds what is wrong with circuits, as an upload does, and makes no job of them
async fn check_job(api: &Api, device: &Device, request: &Request) -> Result<Reply, ApiError> {
    let client = find_client(device, request).await?;
    if client.is_none() {
        verify_cloud_user(device, request).await?;
    }
    check_online(device).await?;
    // they may be of an encrypted project, so nothing that quotes them is logged
    let file =
        CheckFile::from_json(&request.body).map_err(|error| hide_from_log(refuse_file(error)))?;
    let is_pulse_allowed = match client {
        Some((client, _)) => client.is_pulse_allowed,
        None => file.is_pulse_allowed && device.settings.is_cloud_pulse_allowed,
    };
    let config = Arc::clone(&device.runner_config);
    let checked = api
        .checks
        .run(move |is_wanted| find_faults(&config, &file.params, is_pulse_allowed, is_wanted))
        .await
        .map_err(|error| ApiError::Internal(error.to_string()))?;
    let errors = checked.ok_or_else(|| {
        too_many_requests("the device has too many circuits to check now: try again soon")
    })?;
    let errors = errors.map_err(|error| hide_from_log(error.into()))?;
    let faults = errors.into_iter().map(Fault::from_error);
    model(&Faults {
        faults: faults.collect::<Result<_, _>>().map_err(hide_from_log)?,
    })
}

/// One job of the user's, or anyone's for an admin
async fn view_job(device: &Device, request: &Request, job_id: &str) -> Result<Reply, ApiError> {
    check_online(device).await?;
    let caller = verify_caller(device, request).await?;
    model(&get_accessible_job(device, job_id, &caller.user_id, caller.is_admin).await?)
}

/// When a job of the user's, or anyone's for an admin, is likely to start
async fn view_estimate(
    device: &Device,
    request: &Request,
    job_id: &str,
) -> Result<Reply, ApiError> {
    check_online(device).await?;
    let caller = verify_caller(device, request).await?;
    get_accessible_job(device, job_id, &caller.user_id, caller.is_admin).await?;
    if recalibration::is_under_way(&device.db, device.name()).await? {
        return model(&Estimate { starts_at: None });
    }
    let max_idle = get_max_idle_time(&device.settings);
    let (name, runner) = (device.name(), device.public_key());
    let agenda = Agenda::read(&device.db, name, runner, max_idle, Utc::now()).await?;
    let starts_at = agenda.find_start(job_id).map(format_utc);
    model(&Estimate { starts_at })
}

/// Gives a job of an encrypted project its key again, which this runner could not open any more once it had
/// restarted
async fn replace_key(device: &Device, request: &Request, job_id: &str) -> Result<Reply, ApiError> {
    let body = body::read(request)?;
    check_online(device).await?;
    let caller = verify_caller(device, request).await?;
    let mut fields = Fields::of(body)?;
    let sealed_key = fields.required("sealed_key", to_str);
    let sealed_for = fields.required("sealed_for", to_str);
    fields.finish()?;
    let key = SealedKey {
        key: sealed_key.unwrap_or_default(),
        runner: sealed_for.unwrap_or_default(),
    };
    get_accessible_job(device, job_id, &caller.user_id, caller.is_admin).await?;
    open_key(find_job_keys(device)?, job_id, &key)?;
    device.jobs.replace_key(job_id, &key).await?;
    device.wake_heavy_worker();
    device.wake_light_workers();
    success(format!("Job of id {job_id} has its key"))
}

/// Cancels a job for its user or an admin, with the reason the body may give
async fn cancel_job(device: &Device, request: &Request, job_id: &str) -> Result<Reply, ApiError> {
    let client = find_client(device, request).await?;
    let body = body::read(request)?;
    check_online(device).await?;
    let caller = match client {
        Some((_, user_id)) => Caller {
            user_id,
            is_admin: false,
        },
        None => verify_canceller(device, request, job_id).await?,
    };
    let cancellation = read_cancellation(body)?;
    get_accessible_job(device, job_id, &caller.user_id, caller.is_admin).await?;
    let reason = match cancellation {
        Cancellation {
            sealed_reason: Some(reason),
            ..
        } => Reason::Sealed(reason),
        Cancellation {
            reason: Some(reason),
            ..
        } if !CLOUD_REASONS.contains(&reason.as_str())
            && device.jobs.is_encrypted(job_id).await? =>
        {
            return Err(bad_request(
                "the job is encrypted: encrypt the reason as sealed_reason, or give none",
            ));
        }
        Cancellation { reason, .. } => reason.map_or("Cancelled by a user".into(), Reason::Plain),
    };
    actions::cancel(
        &device.jobs,
        &device.db,
        device.cloud_client(),
        job_id,
        reason,
    )
    .await?;
    success(format!("Job of id {job_id} cancelled"))
}

/// Deletes a job and its files
async fn remove_job(device: &Device, request: &Request, job_id: &str) -> Result<Reply, ApiError> {
    check_online(device).await?;
    let caller = verify_caller(device, request).await?;
    let job = get_accessible_job(device, job_id, &caller.user_id, caller.is_admin).await?;
    actions::delete(
        &device.jobs,
        &device.db,
        device.cloud_client(),
        &device.settings,
        &job,
    )
    .await?;
    success(format!("Job of id {job_id} deleted"))
}

/// A page of the user's jobs, of one status if asked
async fn view_jobs(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    check_online(device).await?;
    let user_id = verify_caller(device, request).await?.user_id;
    let mut query = Query::of(request);
    let status = read_status(&mut query, request);
    let skip = read_bounded(&mut query, request, "skip", (0, None)).unwrap_or(0);
    let limit =
        read_bounded(&mut query, request, "limit", (1, Some(MAX_PAGE_SIZE))).unwrap_or(PAGE_SIZE);
    query.finish()?;
    let owner = Some(user_id.as_str()).filter(|id| !id.is_empty());
    let jobs = device.jobs.find(owner, status, skip, Some(limit)).await?;
    let data = jobs
        .iter()
        .map(convert_without_nulls)
        .collect::<Result<_, _>>()?;
    model(&Jobs { skip, limit, data })
}

impl Fault {
    /// The fault that an upload is refused for, unless the server is what is at fault
    fn from_error(error: UploadError) -> Result<Self, ApiError> {
        match error {
            UploadError::Internal(_) => Err(error.into()),
            UploadError::InvalidCircuit {
                message,
                circuit_index,
                line,
                column,
            } => Ok(Self {
                message,
                circuit_index: Some(circuit_index),
                line,
                column,
            }),
            error => Ok(Self {
                message: error.to_string(),
                circuit_index: None,
                line: None,
                column: None,
            }),
        }
    }
}

/// The bytes of the uploaded file
fn read_file_content(upload: Option<FormValue>) -> Result<Vec<u8>, ApiError> {
    match upload {
        Some(FormValue::File(content)) => Ok(content),
        // the Python backend fails to read a text field as a file
        Some(FormValue::Text(_)) => Err(ApiError::Internal("upload_file is no file".to_owned())),
        None => Err(get_job_id_error()),
    }
}

/// The job of the uploaded content. That of an encrypted project is opened to be checked, and kept as it came
fn read_received<'r>(device: &Device, content: &'r [u8]) -> Result<ReceivedFile<'r>, ApiError> {
    let Some(sealed) = SealedJobFile::read(content) else {
        return Ok(ReceivedFile {
            job: read_job_file(content)?,
            kept: Cow::Borrowed(content),
            key: None,
        });
    };
    let SealedJobFile {
        job_id,
        sealed_key,
        sealed_for,
        sealed_file,
    } = sealed;
    let key = SealedKey {
        key: sealed_key,
        runner: sealed_for,
    };
    let opened_key = open_key(find_job_keys(device)?, &job_id, &key)?;
    let kept = STANDARD
        .decode(sealed_file)
        .map_err(|error| refuse_file(error.to_string()))?;
    let content = opened_key
        .open_file(JobPart::Circuits, &kept)
        .map_err(|error| refuse_file(error.to_string()))?;
    let job = read_job_file(&content).map_err(hide_from_log)?;
    if job.job_id != job_id {
        return Err(get_job_id_error());
    }
    Ok(ReceivedFile {
        job,
        kept: Cow::Owned(kept),
        key: Some(key),
    })
}

/// What opens the keys of jobs, which only `qrace-runner start` gives the API
fn find_job_keys(device: &Device) -> Result<&KeyPair, ApiError> {
    device.job_keys.as_ref().ok_or_else(|| {
        precondition_failed("this runner takes no job of an encrypted project, as it was not started with qrace-runner start")
    })
}

/// Opens the key of a job, which has to be encrypted for this runner since it last started
fn open_key(pair: &KeyPair, job_id: &str, key: &SealedKey) -> Result<JobKey, ApiError> {
    if key.runner != pair.public() {
        return Err(precondition_failed(
            "the job is encrypted for another run of this runner: encrypt it for its key of now",
        ));
    }
    JobKey::open(pair, job_id, &key.key)
        .map_err(|error| bad_request(format!("the key of the job: {error}")))
}

/// The error, whose message is not logged if it may quote circuits
fn hide_from_log(error: ApiError) -> ApiError {
    match error {
        ApiError::Status(status, message) => ApiError::Quoting(status, message),
        ApiError::Unexpected(_) | ApiError::Internal(_) => ApiError::Internal(
            "circuits could not be checked, and why is not logged, as it may quote them".to_owned(),
        ),
        error => error,
    }
}

/// The job of the uploaded file, whose id has to be a UUID4
fn read_job_file(content: &[u8]) -> Result<JobFile, ApiError> {
    let job_file = JobFile::from_json(content).map_err(refuse_file)?;
    if !is_uuid4(&job_file.job_id) {
        return Err(get_job_id_error());
    }
    Ok(job_file)
}

/// The answer to a file that is not what it is to be
fn refuse_file(error: String) -> ApiError {
    bad_request(format!("Invalid file: {error}"))
}

/// The answer to an upload with no id to know its job by
fn get_job_id_error() -> ApiError {
    bad_request("The job does not have a valid UUID4 job_id")
}

/// Whether the string is a UUID4 as Python's `uuid` writes one
fn is_uuid4(text: &str) -> bool {
    uuid::Uuid::try_parse(text).is_ok_and(|id| {
        id.hyphenated().to_string() == text
            && id.get_version_num() == 4
            && id.get_variant() == uuid::Variant::RFC4122
    })
}

/// The registered client that signed the request and the id of its user, if it says it is from one.
/// It is found before anything of the request is read, as anyone may send any
async fn find_client(
    device: &Device,
    request: &Request,
) -> Result<Option<(Client, String)>, ApiError> {
    if !is_from_client(request) {
        return Ok(None);
    }
    verify_client(device, request).await.map(Some)
}

/// What a registered client's user may do with the job it submits, as a job's token says it of
/// a user of the cloud's
async fn get_client_claims(
    device: &Device,
    (client, user_id): (Client, String),
    job_id: &str,
) -> Result<Claims, ApiError> {
    let user = get_or_create_user(device, &user_id).await?;
    Ok(Claims {
        job_id: job_id.to_owned(),
        user_id: user.id,
        is_pulse_allowed: client.is_pulse_allowed,
        project_id: None,
    })
}

/// What a user of the cloud's may do with the job they submit, by its token and by what the device
/// lets its cloud do
async fn get_cloud_claims(
    device: &Device,
    request: &Request,
    job_id: &str,
) -> Result<Claims, ApiError> {
    let claims = verify_job_claims(device, request, job_id, false).await?;
    Ok(Claims {
        is_pulse_allowed: claims.is_pulse_allowed && device.settings.is_cloud_pulse_allowed,
        ..claims
    })
}

/// Whether the job is to skip its user's booking and wait in the normal queue
fn read_force_normal_queue(request: &Request) -> Result<bool, ApiError> {
    let mut query = Query::of(request);
    let is_forced = query.read("force_normal_queue", to_bool).unwrap_or(false);
    query.finish()?;
    Ok(is_forced)
}

/// Refuses circuits the device does not take, reading them away from the threads that
/// serve requests
async fn check_circuits(
    api: &Api,
    device: &Device,
    job: JobFile,
    is_pulse_allowed: bool,
    is_encrypted: bool,
) -> Result<(), ApiError> {
    let config = Arc::clone(&device.runner_config);
    let checked = api
        .circuits
        .run_quietly_if(is_encrypted, move || {
            check_upload(&config, &job.params, is_pulse_allowed)
        })
        .await
        .map_err(|error| ApiError::Internal(error.to_string()));
    match checked.and_then(|checked| checked.map_err(ApiError::from)) {
        Err(error) if is_encrypted => Err(hide_from_log(error)),
        checked => checked.map(|_| ()),
    }
}

/// Stores the job and wakes the worker that preprocesses it
async fn queue_job(device: &Device, upload: Upload<'_>) -> Result<Job, ApiError> {
    let job = actions::enqueue(
        &device.jobs,
        &device.db,
        &device.settings,
        &device.runner_config.name,
        upload,
    )
    .await?;
    Ok(job)
}

/// Who asks to cancel the job: the cloud's user, or whoever holds the job's token
async fn verify_canceller(
    device: &Device,
    request: &Request,
    job_id: &str,
) -> Result<Caller, ApiError> {
    match verify_caller(device, request).await {
        Ok(caller) => Ok(caller),
        Err(ApiError::Status(..)) => {
            let claims = decode_token_claims(device, &read_bearer_token(request)?)?;
            if claims.job_id != job_id {
                return Err(forbidden("forbidden"));
            }
            Ok(Caller {
                user_id: claims.user_id,
                is_admin: false,
            })
        }
        Err(error) => Err(error),
    }
}

/// The reason for cancelling that the body gives, if it gives one
fn read_cancellation(body: Option<Json>) -> Result<Cancellation, ApiError> {
    let mut fields = Fields::of(body)?;
    let mut read = |name| {
        let text = fields.given(name, |value| match value {
            Json::Null => Ok(None),
            value => to_str(value).map(Some),
        });
        text.flatten()
    };
    let cancellation = Cancellation {
        reason: read("reason"),
        sealed_reason: read("sealed_reason"),
    };
    fields.finish()?;
    Ok(cancellation)
}

/// The status of the jobs asked for, if one is
fn read_status(query: &mut Query, request: &Request) -> Option<JobStatus> {
    let text = request.query_value("status")?;
    let status = JobStatus::ALL
        .into_iter()
        .find(|status| status.as_str() == text);
    if status.is_none() {
        let message = format!("Input should be {STATUSES}");
        let input = Json::Str(text);
        let detail = Detail::new("enum", &["query", "status"], message, input);
        query
            .errors
            .push(detail.with_context("expected", Json::Str(STATUSES.to_owned())));
    }
    status
}

/// The number of the parameter, if the query has one within the bounds
fn read_bounded(
    query: &mut Query,
    request: &Request,
    name: &str,
    (minimum, maximum): (i64, Option<i64>),
) -> Option<i64> {
    let number = query.read(name, to_int)?;
    let bound = if number < minimum {
        Some((
            "greater_than_equal",
            "greater than or equal to",
            "ge",
            minimum,
        ))
    } else {
        maximum
            .filter(|maximum| number > *maximum)
            .map(|maximum| ("less_than_equal", "less than or equal to", "le", maximum))
    };
    let Some((kind, words, key, limit)) = bound else {
        return Some(number);
    };
    let input = Json::Str(request.query_value(name)?);
    let message = format!("Input should be {words} {limit}");
    let detail = Detail::new(kind, &["query", name], message, input);
    query
        .errors
        .push(detail.with_context(key, Json::Int(limit.to_string())));
    None
}

/// The job without its fields that are null
fn convert_without_nulls(job: &Job) -> Result<Json, ApiError> {
    let text = to_model_json(job)?;
    let value = json::parse(text.as_bytes(), Dialect::Python)
        .map_err(|error| ApiError::Unexpected(error.message.to_owned()))?;
    Ok(value.without_nulls())
}
