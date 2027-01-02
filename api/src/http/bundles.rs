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

//! The files of a project with their history, as git has it.

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use tokio::sync::{Semaphore, SemaphorePermit};
use utoipa::ToSchema;

use super::Shared;
use super::caller::Caller;
use super::files::File;
use crate::error::{ApiError, ErrorBody};
use crate::services::files::{FileError, NewFile, read_history, write_history};

/// The largest bundle that is taken, in bytes.
pub const MAX_BUNDLE_BYTES: usize = 16 << 20;

/// How many bundles are read or written at once, as each takes a lot of memory.
static WORKERS: Semaphore = Semaphore::const_new(2);

/// What became of the circuits in a bundle.
#[derive(Debug, Serialize, ToSchema)]
pub struct BundleFiles {
    files: Vec<File>,
    refused: Vec<RefusedFile>,
}

/// A file that was not taken.
#[derive(Debug, Serialize, ToSchema)]
pub struct RefusedFile {
    path: String,
    detail: String,
    /// Where it is no OpenQASM 3, from 1.
    line: Option<u64>,
}

/// Gets the files of a project with their versions as a git bundle, which `git clone` reads.
#[utoipa::path(
    get,
    path = "/projects/{id}/files/bundle",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project")),
    responses(
        (status = 200, body = Vec<u8>, content_type = "application/octet-stream"),
        (status = 404, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn get_bundle(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(project_id): Path<String>,
) -> Result<Response, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let turn = WORKERS.acquire().await.expect("nobody closes it");
    let versions = shared.files.list_versions_of_project(&project).await?;
    let files = shared.files.list_open(&project, "").await?;
    let bundle = work(turn, move || write_history(&files, &versions))
        .await?
        .map_err(|error| ApiError::Files(error.to_string()))?;
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream"),
        (header::CONTENT_DISPOSITION, "attachment"),
    ];
    Ok((headers, bundle).into_response())
}

/// Adds the circuits of a git repository to a project, each with a version for every commit that changed it.
///
/// The body is a bundle, as `git bundle create files.bundle --all` makes it. A file that is no OpenQASM 3, or whose path is
/// taken, is refused, and the others are kept.
#[utoipa::path(
    post,
    path = "/projects/{id}/files/bundle",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project")),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses(
        (status = 200, body = BundleFiles),
        (status = 404, body = ErrorBody),
        (status = 413, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn add_bundle(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(project_id): Path<String>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<BundleFiles>, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let bundle = body.map_err(|error| ApiError::Rejected(error.status(), error.body_text()))?;
    let turn = WORKERS.acquire().await.expect("nobody closes it");
    let past_files = work(turn, move || read_history(&bundle))
        .await?
        .map_err(|error| ApiError::Invalid(error.to_string()))?;
    if past_files.is_empty() {
        let message = "the repository has no file whose name ends in .qasm";
        return Err(ApiError::Invalid(message.to_owned()));
    }

    let max_bytes = shared.get_max_file_bytes(&project_id).await?;
    let (mut files, mut refused) = (Vec::new(), Vec::new());
    for past in past_files {
        let new = NewFile {
            project: &project,
            user_id: &caller.user.id,
            path: &past.path,
            content: &past.content,
        };
        let created = shared
            .files
            .create_with_versions(&new, &past.versions, max_bytes)
            .await;
        match created {
            Ok(file) => files.push(file.into()),
            Err(error @ FileError::Database(_)) => return Err(error.into()),
            Err(error) => refused.push(RefusedFile {
                path: past.path,
                detail: error.to_string(),
                line: find_line(&error),
            }),
        }
    }
    shared.tell_of_file(&project_id, None).await;
    Ok(Json(BundleFiles { files, refused }))
}

/// Works on a thread of its own. The turn lasts as long as the work, which goes on if the one who asked hangs up.
async fn work<T: Send + 'static>(
    turn: SemaphorePermit<'static>,
    act: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiError> {
    let result = tokio::task::spawn_blocking(move || {
        let _turn = turn;
        act()
    });
    result
        .await
        .map_err(|error| ApiError::Files(error.to_string()))
}

/// Finds the line in which a file is no circuit.
fn find_line(error: &FileError) -> Option<u64> {
    match error {
        FileError::Faulty(fault) => fault.line,
        _ => None,
    }
}
