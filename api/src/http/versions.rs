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

//! What the files of projects were before, for the members.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::Shared;
use super::body::{Body, check_max_length};
use super::caller::Caller;
use super::page::{Page, Part};
use crate::error::{ApiError, ErrorBody};
use crate::services::files;

const MAX_MESSAGE: usize = 200;

/// What a file was at a time.
#[derive(Debug, Serialize, ToSchema)]
pub struct FileVersion {
    id: String,
    file_id: String,
    /// The length of its content.
    bytes: i64,
    /// Empty if its author said nothing of it.
    message: String,
    /// The email of who made it. Left out once they are gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    created_at: DateTime<Utc>,
}

/// A version with its content.
#[derive(Debug, Serialize, ToSchema)]
pub struct OpenFileVersion {
    #[serde(flatten)]
    version: FileVersion,
    content: String,
}

/// What is said of a version.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewFileVersion {
    #[serde(default)]
    message: String,
}

impl From<files::Version> for FileVersion {
    fn from(version: files::Version) -> Self {
        Self {
            id: version.id,
            file_id: version.file_id,
            bytes: version.bytes,
            message: version.message,
            author: version.author,
            created_at: version.created_at,
        }
    }
}

impl From<files::OpenVersion> for OpenFileVersion {
    fn from(open: files::OpenVersion) -> Self {
        Self {
            version: open.version.into(),
            content: open.content,
        }
    }
}

/// Lists the versions of a file, the newest first.
#[utoipa::path(
    get,
    path = "/projects/{id}/files/{file_id}/versions",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ("file_id" = String, Path), Part),
    responses((status = 200, body = Page<FileVersion>), (status = 404, body = ErrorBody), (status = 423, body = ErrorBody))
)]
pub async fn list_versions(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, file_id)): Path<(String, String)>,
    part: Part,
) -> Result<Json<Page<FileVersion>>, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let versions = shared
        .files
        .list_versions(&project, &file_id, part.skip, part.limit)
        .await?;
    Ok(Json(part.hold(versions)))
}

/// Keeps a file as it is now. Without a message, the last version is given if the file has not changed since.
#[utoipa::path(
    post,
    path = "/projects/{id}/files/{file_id}/versions",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ("file_id" = String, Path)),
    request_body = NewFileVersion,
    responses(
        (status = 201, body = OpenFileVersion),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn create_version(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, file_id)): Path<(String, String)>,
    Body(new): Body<NewFileVersion>,
) -> Result<(StatusCode, Json<OpenFileVersion>), ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    check_max_length("message", &new.message, MAX_MESSAGE)?;
    let max_bytes = shared.get_max_file_bytes(&project_id).await?;
    let message = new.message.trim();
    let version = shared
        .files
        .create_version(&project, &file_id, &caller.user.id, message, max_bytes)
        .await?;
    shared.tell_of_file(&project_id, Some(&file_id)).await;
    Ok((StatusCode::CREATED, Json(version.into())))
}

/// Gets a version of a file with its content.
#[utoipa::path(
    get,
    path = "/projects/{id}/files/{file_id}/versions/{version_id}",
    tag = "files",
    params(
        ("id" = String, Path, description = "The id of the project"),
        ("file_id" = String, Path),
        ("version_id" = String, Path),
    ),
    responses((status = 200, body = OpenFileVersion), (status = 404, body = ErrorBody), (status = 423, body = ErrorBody))
)]
pub async fn get_version(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, file_id, id)): Path<(String, String, String)>,
) -> Result<Json<OpenFileVersion>, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let version = shared.files.get_version(&project, &file_id, &id).await?;
    Ok(Json(version.into()))
}

/// Deletes a version of a file, which makes room. The file stays as it is.
#[utoipa::path(
    delete,
    path = "/projects/{id}/files/{file_id}/versions/{version_id}",
    tag = "files",
    params(
        ("id" = String, Path, description = "The id of the project"),
        ("file_id" = String, Path),
        ("version_id" = String, Path),
    ),
    responses((status = 204, description = "Deleted"), (status = 404, body = ErrorBody), (status = 423, body = ErrorBody))
)]
pub async fn delete_version(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, file_id, id)): Path<(String, String, String)>,
) -> Result<StatusCode, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    shared.files.delete_version(&project, &file_id, &id).await?;
    shared.tell_of_file(&project_id, Some(&file_id)).await;
    Ok(StatusCode::NO_CONTENT)
}
