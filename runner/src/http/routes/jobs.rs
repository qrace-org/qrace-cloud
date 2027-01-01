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

use std::sync::Arc;

use chrono::Utc;
use serde::Serialize;

use crate::http::device::Device;
use crate::http::middleware::auth::{
    Caller, check_online, decode_token_claims, get_accessible_job, is_from_client,
    read_bearer_token, verify_caller, verify_client, verify_cloud_user, verify_job_claims,
};
use crate::http::reply::{
    ApiError, Reply, bad_request, forbidden, model, success, too_many_requests,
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
use crate::libs::validation::json::{self, Dialect, Json};
use crate::libs::validation::values::{Detail, to_bool, to_int, to_str};
use crate::services::access::Claims;
use crate::services::access::clients::Client;
use crate::services::jobs::actions::{self, Upload};
use crate::services::jobs::upkeep::get_max_idle_time;
use crate::services::jobs::{Agenda, CheckFile, Job, JobFile, JobStatus};
use crate::services::recalibration;

pub(super) const ROUTES: &[Route] = routes![
    POST "/jobs" => submit_job(api, device, request),
    POST "/jobs/check" => check_job(api, device, request),
    GET "/jobs/{job_id}" => view_job(device, request, job_id),
    GET "/jobs/{job_id}/estimate" => view_estimate(device, request, job_id),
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

/// Queues the job of an uploaded file
async fn submit_job(api: &Api, device: &Device, request: &Request) -> Result<Reply, ApiError> {
    let client = find_client(device, request).await?;
    let upload = read_form(request)?.take("upload_file");
    check_online(device).await?;
    let content = read_file_content(upload)?;
    let job_file = read_job_file(&content)?;
    let claims = match client {
        Some(client) => get_client_claims(device, client, &job_file.job_id).await?,
        None => get_cloud_claims(device, request, &job_file.job_id).await?,
    };
    let is_booking_excluded = read_force_normal_queue(request)?;
    actions::check_new(&device.jobs, &claims.job_id).await?;
    let upload = Upload {
        job_id: claims.job_id,
        user_id: claims.user_id,
        content: &content,
        estimated_duration: job_file.get_min_duration(),
        is_booking_excluded,
    };
    check_circuits(api, device, job_file, claims.is_pulse_allowed).await?;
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
    let file = CheckFile::from_json(&request.body).map_err(refuse_file)?;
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
    })??;
    let faults = errors.into_iter().map(Fault::from_error);
    model(&Faults {
        faults: faults.collect::<Result<_, _>>()?,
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
    let agenda = Agenda::read(&device.db, device.name(), max_idle, Utc::now()).await?;
    let starts_at = agenda.find_start(job_id).map(format_utc);
    model(&Estimate { starts_at })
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
    let reason = read_reason(body)?;
    get_accessible_job(device, job_id, &caller.user_id, caller.is_admin).await?;
    let reason = reason.unwrap_or_else(|| "Cancelled by a user".to_owned());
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
) -> Result<(), ApiError> {
    let config = Arc::clone(&device.runner_config);
    api.circuits
        .run(move || check_upload(&config, &job.params, is_pulse_allowed))
        .await
        .map_err(|error| ApiError::Internal(error.to_string()))??;
    Ok(())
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
fn read_reason(body: Option<Json>) -> Result<Option<String>, ApiError> {
    let mut fields = Fields::of(body)?;
    let reason = fields.given("reason", |value| match value {
        Json::Null => Ok(None),
        value => to_str(value).map(Some),
    });
    fields.finish()?;
    Ok(reason.flatten())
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
