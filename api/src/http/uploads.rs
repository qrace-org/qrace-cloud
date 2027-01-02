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

//! The files of jobs: the circuits that a program sends, and what they measured.
//!
//! A program shows the token of the job here, and not that of its project.

use std::sync::Arc;

use axum::Json;
use axum::extract::{FromRequestParts, Multipart, Path, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use http_range_header::parse_range_header;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tower_http::services::ServeFile;
use utoipa::ToSchema;

use super::Shared;
use super::body::Body;
use super::caller::{SignedIn, find_token};
use super::jobs::{Cancellation, cancel};
use crate::error::{ApiError, ErrorBody};
use crate::libs::crypto::{JobKey, JobPart};
use crate::services::devices::Asker;
use crate::services::jobs::{Data, Delivery, Download, Job, JobShape};

/// The job whose token a program shows, without its result, and its key if it is encrypted.
#[derive(Debug)]
pub struct TokenJob(Job, Option<JobKey>);

/// That it was done, in the words of a runner.
#[derive(Debug, Serialize, ToSchema)]
pub struct Done {
    detail: String,
}

/// The form of an upload.
// For the description of the API only.
#[derive(ToSchema)]
#[expect(dead_code, reason = "only its description is used")]
pub struct Upload {
    /// `{"job_id": "…", "params": {"circuits": [{"name": "…", "qasm": "…", "num_clbits": 2}], "shots": 1024,
    /// "meas_level": 2, "meas_return": "single"}}`
    #[schema(format = Binary, content_media_type = "application/json")]
    upload_file: String,
}

/// What a cloud reads of the file. The device reads the rest.
#[derive(Debug, Deserialize)]
struct JobFile {
    job_id: String,
    params: Option<Box<RawValue>>,
}

/// The longest name of a circuit that is kept, in letters.
const MAX_NAME: usize = 200;

/// What a cloud reads of the parameters of a job, for its list and the statistics.
#[derive(Debug, Default, Deserialize)]
struct JobParams {
    #[serde(default)]
    circuits: Vec<JobCircuit>,
    shots: Option<i64>,
    meas_level: Option<i64>,
    meas_return: Option<String>,
}

/// What a cloud reads of a circuit.
#[derive(Debug, Deserialize)]
struct JobCircuit {
    name: Option<String>,
}

impl FromRequestParts<Arc<Shared>> for TokenJob {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, shared: &Arc<Shared>) -> Result<Self, ApiError> {
        let token = find_token(&parts.headers).ok_or(ApiError::Unknown)?;
        let job = shared.jobs.find_by_token(token).await?;
        let job = job.ok_or(ApiError::Unknown)?;
        let key = shared.open_job_key_with_token(&job, token).await?;
        Ok(Self(job, key))
    }
}

/// Sends the circuits of a job, with the job's own token.
///
/// The device says at once whether it runs them. If it does not, or is not available any more, the job has failed.
#[utoipa::path(
    post,
    path = "/uploads",
    tag = "jobs",
    request_body(content = Upload, content_type = "multipart/form-data"),
    responses(
        (status = 200, body = Done),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 413, body = ErrorBody),
        (status = 423, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn upload_circuits(
    State(shared): State<Arc<Shared>>,
    TokenJob(job, key): TokenJob,
    form: Multipart,
) -> Result<Json<Done>, ApiError> {
    let content = read_file(form).await?;
    let file: JobFile = serde_json::from_slice(&content)
        .map_err(|error| ApiError::Invalid(format!("upload_file is no job: {error}")))?;
    if file.job_id != job.id {
        let message = "the job_id in upload_file is not that of the token's job";
        return Err(ApiError::Invalid(message.to_owned()));
    }
    let shape = read_shape(file.params.as_deref());
    shared
        .courier
        .accept(&job, &content, &shape, key.as_ref())
        .await?;
    Ok(Json(Done {
        detail: format!("the job {} is taken", job.id),
    }))
}

/// Cancels a job, with the job's own token.
#[utoipa::path(
    post,
    path = "/uploads/{id}/cancel",
    tag = "jobs",
    params(("id" = String, Path)),
    request_body = Cancellation,
    responses(
        (status = 200, body = Done),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 423, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn cancel_upload(
    State(shared): State<Arc<Shared>>,
    TokenJob(job, key): TokenJob,
    Path(id): Path<String>,
    Body(cancellation): Body<Cancellation>,
) -> Result<Json<Done>, ApiError> {
    if job.id != id {
        return Err(ApiError::NotFound("such job"));
    }
    let asker = Asker {
        user_id: job.user_id.clone().unwrap_or_default(),
        ..Asker::default()
    };
    cancel(&shared, &job, &asker, cancellation, key.as_ref()).await?;
    Ok(Json(Done {
        detail: format!("the job {id} is cancelled"),
    }))
}

/// Gets the file of all that a job measured, which numpy opens. With the job's own token, or as the one whose job it is.
#[utoipa::path(
    get,
    path = "/jobs/{id}/data",
    tag = "jobs",
    params(("id" = String, Path)),
    responses(
        (status = 200, body = Vec<u8>, content_type = "application/octet-stream"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 410, body = ErrorBody),
        (status = 423, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn get_data(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    request: Request,
) -> Result<Response, ApiError> {
    let (job, key, request) = find_job(&shared, &id, request).await?;
    let name = format!("{}.npz", job.id);
    if job.data == Data::Remote
        && let Some(download) = shared.courier.fetch_data(&job.device, &job.id).await?
    {
        let kind = "application/octet-stream";
        return match key {
            Some(key) => serve_sealed(download, &key, JobPart::Measurements, kind, &name, None),
            None => Ok(serve_download(download, kind, &name)),
        };
    }
    if shared.jobs.get(&job.id).await?.data != Data::Kept {
        return Err(ApiError::NotFound("data of this job"));
    }
    let path = shared.job_files.data_of(&job.id, job.is_encrypted());
    if let Some(key) = key {
        let (file, kind) = (
            Download::open_kept(&path).await?,
            "application/octet-stream",
        );
        let range = request.headers().get(header::RANGE);
        return serve_sealed(file, &key, JobPart::Measurements, kind, &name, range);
    }
    serve_file(&path, &name, request).await
}

/// Gets the circuits of a job, as its program sent them. With the job's own token, or as the one whose job it is.
#[utoipa::path(
    get,
    path = "/jobs/{id}/circuits",
    tag = "jobs",
    params(("id" = String, Path)),
    responses(
        (status = 200, body = Object, content_type = "application/json"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 410, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn get_circuits(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    request: Request,
) -> Result<Response, ApiError> {
    let (job, key, request) = find_job(&shared, &id, request).await?;
    if job.delivery == Delivery::Awaited {
        return Err(ApiError::NotFound("circuit in this job yet"));
    }
    let (path, name) = (
        shared.job_files.circuits_of(&job.id, job.is_encrypted()),
        format!("{}.json", job.id),
    );
    if let Some(key) = key {
        let (file, kind) = (Download::open_kept(&path).await?, "application/json");
        let range = request.headers().get(header::RANGE);
        return serve_sealed(file, &key, JobPart::Circuits, kind, &name, range);
    }
    serve_file(&path, &name, request).await
}

/// Reads what the circuits of a job are like. Whether that makes sense is for the device to say.
fn read_shape(params: Option<&RawValue>) -> JobShape {
    let params = params.and_then(|params| serde_json::from_str::<JobParams>(params.get()).ok());
    params
        .map(|params| JobShape {
            circuit_name: params
                .circuits
                .first()
                .and_then(|circuit| circuit.name.as_ref())
                .map(|name| name.chars().take(MAX_NAME).collect()),
            circuit_count: i64::try_from(params.circuits.len()).ok(),
            shots: params.shots,
            meas_level: params.meas_level,
            meas_return: params
                .meas_return
                .filter(|kind| ["single", "avg"].contains(&kind.as_str())),
        })
        .unwrap_or_default()
}

/// Finds a job for whoever shows its own token, or whose it is, and its key if it is encrypted.
async fn find_job(
    shared: &Arc<Shared>,
    id: &str,
    request: Request,
) -> Result<(Job, Option<JobKey>, Request), ApiError> {
    let (mut parts, body) = request.into_parts();
    let job = match find_token(&parts.headers) {
        Some(token) => shared.jobs.find_by_token(token).await?.zip(Some(token)),
        None => None,
    };
    let (job, key) = match job {
        Some((job, token)) if job.id == id => {
            let key = shared.open_job_key_with_token(&job, token).await?;
            (job, key)
        }
        Some(_) => return Err(ApiError::NotFound("such job")),
        None => {
            let signed_in = SignedIn::from_request_parts(&mut parts, shared).await?;
            let job = shared.find_job(&signed_in, id).await?;
            let key = shared.open_job_key(&signed_in, &job).await?;
            (job, key)
        }
    };
    Ok((job, key, Request::from_parts(parts, body)))
}

/// Answers with a file, or the part of it that is asked for, which a browser is to save and not to show.
async fn serve_file(
    path: &std::path::Path,
    name: &str,
    request: Request,
) -> Result<Response, ApiError> {
    let served = ServeFile::new(path).try_call(request).await;
    let mut response = served
        .map_err(|error| ApiError::Files(error.to_string()))?
        .into_response();
    if response.status() == StatusCode::NOT_FOUND {
        return Err(ApiError::Files(format!("{} is gone", path.display())));
    }
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_DISPOSITION, name_attachment(name));
    Ok(response)
}

/// Answers with a file that its device still sends. It is always the whole.
fn serve_download(download: Download, kind: &'static str, name: &str) -> Response {
    let headers = [
        (header::CONTENT_TYPE, HeaderValue::from_static(kind)),
        (header::CONTENT_LENGTH, HeaderValue::from(download.length)),
        (header::CONTENT_DISPOSITION, name_attachment(name)),
    ];
    (headers, axum::body::Body::from_stream(download.read())).into_response()
}

/// Answers with what is in an encrypted file, or the part of it that is asked for, as [`serve_file`] does.
fn serve_sealed(
    download: Download,
    key: &JobKey,
    part: JobPart,
    kind: &'static str,
    name: &str,
    range: Option<&HeaderValue>,
) -> Result<Response, ApiError> {
    let broken = |_| ApiError::Broken(format!("the file {name}"));
    let file = key.open_file(part, download.length).map_err(broken)?;
    let length = file.length();
    let asked = range.and_then(|range| parse_range_header(range.to_str().ok()?).ok());
    let (status, bytes) = match asked.map(|asked| asked.validate(length)) {
        Some(Err(_)) => {
            let headers = [(header::CONTENT_RANGE, format!("bytes */{length}"))];
            return Ok((StatusCode::RANGE_NOT_SATISFIABLE, headers).into_response());
        }
        // Who asks for several parts gets the whole.
        Some(Ok(ranges)) if ranges.len() == 1 => {
            let bytes = *ranges[0].start()..ranges[0].end() + 1;
            (StatusCode::PARTIAL_CONTENT, bytes)
        }
        _ => (StatusCode::OK, 0..length),
    };
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(header::CONTENT_DISPOSITION, name_attachment(name));
    headers.insert(header::CONTENT_LENGTH, (bytes.end - bytes.start).into());
    if status == StatusCode::PARTIAL_CONTENT {
        let place = format!("bytes {}-{}/{length}", bytes.start, bytes.end - 1);
        let place = HeaderValue::try_from(place).expect("numbers are plain letters");
        headers.insert(header::CONTENT_RANGE, place);
    }
    let body = axum::body::Body::from_stream(download.read_open(file, bytes));
    Ok((status, headers, body).into_response())
}

/// Says that a browser is to save an answer as a file of the name.
fn name_attachment(name: &str) -> HeaderValue {
    let disposition = format!("attachment; filename=\"{name}\"");
    HeaderValue::try_from(disposition).expect("an id has plain letters")
}

/// Reads the one file of a form.
async fn read_file(mut form: Multipart) -> Result<Vec<u8>, ApiError> {
    loop {
        let field = form.next_field().await;
        let Some(field) =
            field.map_err(|error| ApiError::Rejected(error.status(), error.body_text()))?
        else {
            let message = "the form has no file upload_file";
            return Err(ApiError::Invalid(message.to_owned()));
        };
        if field.name() == Some("upload_file") {
            let content = field.bytes().await;
            return content
                .map(Vec::from)
                .map_err(|error| ApiError::Rejected(error.status(), error.body_text()));
        }
    }
}
