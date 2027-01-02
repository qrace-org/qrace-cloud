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

//! The files of projects, for their members.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::body::{Body, check_length};
use super::caller::Caller;
use super::events::Change;
use super::{Shared, write_note};
use crate::error::{ApiError, ErrorBody};
use crate::libs::db::DbError;
use crate::services::accounts::{OpenProject, User};
use crate::services::files::{self, NewChanges, NewFile, TextChange, write_archive};

/// The largest body with the content of a file, in bytes. JSON takes more of them for some letters than the file does.
pub const MAX_BODY_BYTES: usize = 8 << 20;

const MAX_CLIENT_ID: usize = 100;

/// A circuit in OpenQASM 3 that the members of a project write together.
#[derive(Debug, Serialize, ToSchema)]
pub struct File {
    id: String,
    /// With its folders, as `bell/pair.qasm`. A folder is there as long as a file is in it.
    path: String,
    /// The length of its content.
    bytes: i64,
    /// How many changes its content has had.
    revision: i64,
    created_at: DateTime<Utc>,
    /// When its content last changed.
    updated_at: DateTime<Utc>,
}

/// A file with its content.
#[derive(Debug, Serialize, ToSchema)]
pub struct OpenFile {
    #[serde(flatten)]
    file: File,
    content: String,
    /// The revision after the last change of the page that was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    client_revision: Option<i64>,
}

/// The files of a project.
#[derive(Debug, Serialize, ToSchema)]
pub struct FileList {
    /// By path.
    files: Vec<File>,
    /// What they have together, with their versions.
    used_bytes: i64,
    /// How many they may have together.
    max_bytes: i64,
}

/// A file to be.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewFileBody {
    path: String,
    #[serde(default)]
    content: String,
}

/// Another path for a file, which may be in another folder.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FilePatch {
    path: String,
}

/// Another path for a folder.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderPatch {
    folder: String,
    path: String,
}

/// A folder of a project.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Folder {
    /// Its path, as `bell` or `bell/pairs`.
    folder: String,
}

/// Which files are to be in an archive.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ArchiveFolder {
    /// The path of a folder. All files are in the archive without one.
    #[serde(default)]
    folder: String,
}

/// What is to be in a file, in place of all that is there.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FileContent {
    content: String,
}

/// Changes to a file, one after the other.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FileChanges {
    /// A name for the open page that they were made in, by which it finds its own among those of others.
    client_id: String,
    /// That of the file which they were made to.
    revision: i64,
    /// Each as the JSON of a `ChangeSet` of CodeMirror: `[3, [1, "b"], 2]` keeps three letters, puts `b` in place of one, and
    /// keeps two.
    #[schema(value_type = Vec<Vec<Object>>)]
    changes: Vec<TextChange>,
}

/// A change to a file.
#[derive(Debug, Serialize, ToSchema)]
pub struct FileChange {
    client_id: String,
    /// The JSON of a `ChangeSet` of CodeMirror.
    #[schema(value_type = Vec<Object>)]
    change: TextChange,
}

/// The revision that someone has seen.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Client {
    /// The name of an open page that changed the file, to be told how far its changes were taken.
    client_id: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Since {
    since: i64,
}

/// Where someone writes in a file.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CursorBody {
    /// The name of their open page.
    client_id: String,
    /// Left out if they have closed the file.
    selection: Option<Selection>,
}

/// What is selected in a file, in letters from its start as JavaScript counts them. Both are the same at a cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Selection {
    /// Where the selection began.
    anchor: u32,
    /// Where it has come to.
    head: u32,
}

impl From<files::File> for File {
    fn from(file: files::File) -> Self {
        Self {
            id: file.id,
            path: file.path,
            bytes: file.bytes,
            revision: file.revision,
            created_at: file.created_at,
            updated_at: file.updated_at,
        }
    }
}

impl From<files::OpenFile> for OpenFile {
    fn from(open: files::OpenFile) -> Self {
        Self {
            file: open.file.into(),
            content: open.content,
            client_revision: None,
        }
    }
}

impl From<files::Change> for FileChange {
    fn from(change: files::Change) -> Self {
        Self {
            client_id: change.client_id,
            change: change.change,
        }
    }
}

impl Shared {
    /// Writes down who deleted something in a project: by its path, or by the ids of its files if nobody but members may read that.
    async fn note_deletion(
        &self,
        user: &User,
        action: &str,
        project: &OpenProject,
        path: &str,
        ids: &[&str],
    ) -> Result<(), ApiError> {
        if !project.is_encrypted()
            // Whoever encrypts it meanwhile waits, and then hides the path. Whoever has done so since is a conflict here.
            && let Ok(mut unchanged) = self.files.begin_change(project).await
        {
            let subject = format!("{} {path}", project.id());
            write_note(&mut *unchanged, &user.id, action, &subject).await?;
            unchanged.commit().await.map_err(DbError::from)?;
            return Ok(());
        }
        let subject = format!("{} {}", project.id(), ids.join(" "));
        Ok(self.note(user, action, &subject).await?)
    }

    /// What the files of a project may have together: what all projects may, and what this one was given.
    pub(super) async fn get_max_file_bytes(&self, project_id: &str) -> Result<i64, ApiError> {
        let project = self.projects.get(project_id).await?;
        let max_bytes = self.config.limits.max_project_file_bytes;
        Ok(max_bytes.saturating_add(project.extra_file_bytes))
    }

    /// Tells the members of a project who look that a file has changed, or several for `None`.
    pub(super) async fn tell_of_file(&self, project_id: &str, id: Option<&str>) {
        let change = Change::File {
            project_id: project_id.to_owned(),
            id: id.map(str::to_owned),
            revision: None,
        };
        Self::log_untold(self.tell_members_of(project_id, change).await);
    }

    /// Tells the members of a project who look that the content of a file has changed.
    async fn tell_of_content(&self, file: &files::File) {
        let change = Change::File {
            project_id: file.project_id.clone(),
            id: Some(file.id.clone()),
            revision: Some(file.revision),
        };
        Self::log_untold(self.tell_members_of(&file.project_id, change).await);
    }
}

/// Lists the files of a project that one is a member of.
#[utoipa::path(
    get,
    path = "/projects/{id}/files",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project")),
    responses((status = 200, body = FileList), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody), (status = 423, body = ErrorBody))
)]
pub async fn list_files(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(project_id): Path<String>,
) -> Result<Json<FileList>, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let files = shared.files.list(&project).await?;
    Ok(Json(FileList {
        files: files.into_iter().map(File::from).collect(),
        used_bytes: shared.files.count_bytes(&project_id).await?,
        max_bytes: shared.get_max_file_bytes(&project_id).await?,
    }))
}

/// Creates a file. Its name ends in `.qasm`, and what is in it has to be OpenQASM 3. An error of it has its `line` and `column`.
#[utoipa::path(
    post,
    path = "/projects/{id}/files",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project")),
    request_body = NewFileBody,
    responses(
        (status = 201, body = File),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn create_file(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(project_id): Path<String>,
    Body(new): Body<NewFileBody>,
) -> Result<(StatusCode, Json<File>), ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let new = NewFile {
        project: &project,
        user_id: &caller.user.id,
        path: &new.path,
        content: &new.content,
    };
    let max_bytes = shared.get_max_file_bytes(&project_id).await?;
    let file = shared.files.create(&new, max_bytes).await?;
    shared.tell_of_file(&project_id, Some(&file.id)).await;
    Ok((StatusCode::CREATED, Json(file.into())))
}

/// Gets the files in a folder as a `.zip`, or all of a project.
#[utoipa::path(
    get,
    path = "/projects/{id}/files/archive",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ArchiveFolder),
    responses(
        (status = 200, body = Vec<u8>, content_type = "application/zip"),
        (status = 404, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn get_archive(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(project_id): Path<String>,
    Query(ArchiveFolder { folder }): Query<ArchiveFolder>,
) -> Result<Response, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let files = shared.files.list_open(&project, &folder).await?;
    // In a thread of its own, as others would wait for it.
    let archive = tokio::task::spawn_blocking(move || write_archive(&files, &folder))
        .await
        .map_err(|error| ApiError::Files(error.to_string()))?
        .map_err(|error| ApiError::Files(error.to_string()))?;
    let headers = [
        (header::CONTENT_TYPE, "application/zip"),
        // The page names it, as a name here could have plain letters only.
        (header::CONTENT_DISPOSITION, "attachment"),
    ];
    Ok((headers, archive).into_response())
}

/// Gives a folder another path, with all that is in it.
#[utoipa::path(
    patch,
    path = "/projects/{id}/files",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project")),
    request_body = FolderPatch,
    responses(
        (status = 204, description = "Renamed"),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn rename_folder(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(project_id): Path<String>,
    Body(patch): Body<FolderPatch>,
) -> Result<StatusCode, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    shared
        .files
        .rename_folder(&project, &patch.folder, &patch.path)
        .await?;
    shared.tell_of_file(&project_id, None).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes a folder with all that is in it.
#[utoipa::path(
    delete,
    path = "/projects/{id}/files",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), Folder),
    responses((status = 204, description = "Deleted"), (status = 404, body = ErrorBody), (status = 423, body = ErrorBody))
)]
pub async fn delete_folder(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(project_id): Path<String>,
    Query(Folder { folder }): Query<Folder>,
) -> Result<StatusCode, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let files = shared.files.delete_folder(&project, &folder).await?;
    let ids: Vec<&str> = files.iter().map(|file| file.id.as_str()).collect();
    let note = shared.note_deletion(&caller.user, "delete-folder", &project, &folder, &ids);
    note.await?;
    shared.tell_of_file(&project_id, None).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Gets a file with its content.
#[utoipa::path(
    get,
    path = "/projects/{id}/files/{file_id}",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ("file_id" = String, Path), Client),
    responses((status = 200, body = OpenFile), (status = 404, body = ErrorBody), (status = 423, body = ErrorBody))
)]
pub async fn get_file(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, id)): Path<(String, String)>,
    Query(Client { client_id }): Query<Client>,
) -> Result<Json<OpenFile>, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let mut open = OpenFile::from(shared.files.get(&project, &id).await?);
    if let Some(client_id) = client_id {
        // After the content, so that it is beyond the file's revision if the content does not have the change.
        open.client_revision = shared.files.find_client_revision(&id, &client_id).await?;
    }
    Ok(Json(open))
}

/// Gives a file another path.
#[utoipa::path(
    patch,
    path = "/projects/{id}/files/{file_id}",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ("file_id" = String, Path)),
    request_body = FilePatch,
    responses(
        (status = 200, body = File),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn rename_file(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, id)): Path<(String, String)>,
    Body(patch): Body<FilePatch>,
) -> Result<Json<File>, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let file = shared.files.rename(&project, &id, &patch.path).await?;
    shared.tell_of_file(&project_id, Some(&id)).await;
    Ok(Json(file.into()))
}

/// Deletes a file.
#[utoipa::path(
    delete,
    path = "/projects/{id}/files/{file_id}",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ("file_id" = String, Path)),
    responses((status = 204, description = "Deleted"), (status = 404, body = ErrorBody), (status = 423, body = ErrorBody))
)]
pub async fn delete_file(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let file = shared.files.delete(&project, &id).await?;
    let ids = [file.id.as_str()];
    let note = shared.note_deletion(&caller.user, "delete-file", &project, &file.path, &ids);
    note.await?;
    shared.tell_of_file(&project_id, Some(&id)).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Puts something else in a file. Whoever writes in it sees it change.
#[utoipa::path(
    put,
    path = "/projects/{id}/files/{file_id}/content",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ("file_id" = String, Path)),
    request_body = FileContent,
    responses(
        (status = 200, body = File),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn replace_content(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, id)): Path<(String, String)>,
    Body(new): Body<FileContent>,
) -> Result<Json<File>, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let max_bytes = shared.get_max_file_bytes(&project_id).await?;
    let file = shared
        .files
        .replace(&project, &id, &caller.user.id, &new.content, max_bytes)
        .await?;
    shared.tell_of_content(&file).await;
    Ok(Json(file.into()))
}

/// Lists the changes to a file since a revision, the oldest first. Those of a day ago may be gone.
#[utoipa::path(
    get,
    path = "/projects/{id}/files/{file_id}/changes",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ("file_id" = String, Path), Since),
    responses(
        (status = 200, body = Vec<FileChange>),
        (status = 404, body = ErrorBody),
        (status = 410, description = "They are not kept any more: get the file", body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn list_file_changes(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, id)): Path<(String, String)>,
    Query(Since { since }): Query<Since>,
) -> Result<Json<Vec<FileChange>>, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    let changes = shared.files.list_changes(&project, &id, since).await?;
    Ok(Json(changes.into_iter().map(FileChange::from).collect()))
}

/// Changes a file that others may write in too. It is refused if the file has changed since `revision`: then get the changes
/// of the others, and make one's own fit them.
#[utoipa::path(
    post,
    path = "/projects/{id}/files/{file_id}/changes",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ("file_id" = String, Path)),
    request_body = FileChanges,
    responses(
        (status = 200, body = File),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn change_file(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, id)): Path<(String, String)>,
    Body(new): Body<FileChanges>,
) -> Result<Json<File>, ApiError> {
    let project = shared.open_project(&caller, &project_id).await?;
    check_length("client_id", &new.client_id, MAX_CLIENT_ID)?;
    let changes = NewChanges {
        user_id: &caller.user.id,
        client_id: &new.client_id,
        revision: new.revision,
        changes: &new.changes,
    };
    let max_bytes = shared.get_max_file_bytes(&project_id).await?;
    let file = shared
        .files
        .change(&project, &id, &changes, max_bytes)
        .await?;
    shared.tell_of_content(&file).await;
    Ok(Json(file.into()))
}

/// Shows the others who have a file open where one writes in it. Nothing of it is kept.
#[utoipa::path(
    post,
    path = "/projects/{id}/files/{file_id}/cursor",
    tag = "files",
    params(("id" = String, Path, description = "The id of the project"), ("file_id" = String, Path)),
    request_body = CursorBody,
    responses((status = 204, description = "Shown"), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody), (status = 423, body = ErrorBody))
)]
pub async fn show_cursor(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((project_id, id)): Path<(String, String)>,
    Body(cursor): Body<CursorBody>,
) -> Result<StatusCode, ApiError> {
    shared.open_project(&caller, &project_id).await?;
    check_length("client_id", &cursor.client_id, MAX_CLIENT_ID)?;
    shared.files.check_exists(&project_id, &id).await?;
    let change = Change::Cursor {
        project_id: project_id.clone(),
        file_id: id,
        client_id: cursor.client_id,
        email: caller.user.email,
        selection: cursor.selection,
    };
    shared.tell_members_of(&project_id, change).await?;
    Ok(StatusCode::NO_CONTENT)
}
