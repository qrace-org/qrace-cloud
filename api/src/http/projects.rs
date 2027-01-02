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

//! Projects and their members.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::Shared;
use super::body::{Body, check_length, check_max_length};
use super::caller::{Admin, Caller};
use super::page::{Page, Part};
use crate::error::{ApiError, ErrorBody};
use crate::services::accounts;
use crate::services::accounts::ProjectChange;

const MAX_NAME: usize = 100;
const MAX_DESCRIPTION: usize = 2000;
/// Some thirty years, which nobody means to give.
const MAX_QPU_SECONDS: f64 = 1e9;
/// A tebibyte.
const MAX_FILE_BYTES: i64 = 1 << 40;

/// A group of users with time on the devices.
#[derive(Debug, Serialize, ToSchema)]
pub struct Project {
    id: String,
    name: String,
    description: String,
    /// The user who may change it, and its members.
    owner_id: String,
    /// Whether it is the one that a user has to themselves.
    is_personal: bool,
    /// Whether it may run jobs.
    is_active: bool,
    /// Whether its jobs may have pulses of their own.
    is_pulse_allowed: bool,
    /// Whether only its members can open what is in it.
    is_encrypted: bool,
    /// Whether jobs from before it was encrypted are still stored in the clear somewhere, so that not all of it is encrypted yet.
    has_clear_copies: bool,
    /// The time left on the devices, which its last job may have made negative.
    qpu_seconds: f64,
    /// What it may keep as files beyond the limit that each project has.
    extra_file_bytes: i64,
    /// How many users are in it, its owner too.
    member_count: i64,
    created_at: DateTime<Utc>,
}

impl From<accounts::Project> for Project {
    fn from(project: accounts::Project) -> Self {
        Self {
            id: project.id,
            name: project.name,
            description: project.description,
            owner_id: project.owner_id,
            is_personal: project.is_personal,
            is_active: project.is_active,
            is_pulse_allowed: project.is_pulse_allowed,
            is_encrypted: project.is_encrypted,
            has_clear_copies: project.has_clear_copies,
            qpu_seconds: project.qpu_seconds,
            extra_file_bytes: project.extra_file_bytes,
            member_count: project.member_count,
            created_at: project.created_at,
        }
    }
}

/// What someone who has the id of a project learns of it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectName {
    id: String,
    name: String,
}

impl From<accounts::ProjectName> for ProjectName {
    fn from(project: accounts::ProjectName) -> Self {
        Self {
            id: project.id,
            name: project.name,
        }
    }
}

/// A user in a project.
#[derive(Debug, Serialize, ToSchema)]
pub struct Member {
    user_id: String,
    email: String,
}

impl From<accounts::User> for Member {
    fn from(user: accounts::User) -> Self {
        Self {
            user_id: user.id,
            email: user.email,
        }
    }
}

/// A project to be.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewProject {
    name: String,
    #[serde(default)]
    description: String,
    /// The email of a user who has signed in before.
    owner_email: String,
    #[serde(default)]
    qpu_seconds: f64,
    /// Whether it is encrypted from its start. Only for a project of one's own.
    #[serde(default)]
    is_encrypted: bool,
}

/// What to change of a project. What is left out stays.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectPatch {
    /// For the owner.
    name: Option<String>,
    /// For the owner.
    description: Option<String>,
    /// The user who becomes the owner. For the owner. If they are disabled, an administrator chooses one of its members.
    owner_id: Option<String>,
    /// For administrators.
    is_active: Option<bool>,
    /// For administrators.
    is_pulse_allowed: Option<bool>,
    /// The time to add to what is left, or to take from it if negative. For administrators.
    added_qpu_seconds: Option<f64>,
    /// The storage to add for its files, or to take from it if negative. For administrators.
    added_file_bytes: Option<i64>,
}

/// A member to be.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewMember {
    /// The email of a user who has signed in before.
    email: String,
}

/// Whose projects to list.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Whose {
    /// All projects, for administrators, and not only one's own.
    #[serde(default)]
    all: bool,
}

/// Lists one's projects, by name.
#[utoipa::path(
    get,
    path = "/projects",
    tag = "projects",
    params(Whose, Part),
    responses((status = 200, body = Page<Project>), (status = 401, body = ErrorBody))
)]
pub async fn list_projects(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Query(whose): Query<Whose>,
    part: Part,
) -> Result<Json<Page<Project>>, ApiError> {
    if whose.all && !caller.user.is_admin {
        return Err(ApiError::Forbidden(
            "only an administrator may list all projects".to_owned(),
        ));
    }
    let member = (!whose.all).then_some(caller.user.id.as_str());
    Ok(Json(part.hold(
        shared.projects.list(member, part.skip, part.limit).await?,
    )))
}

/// Creates a project. For administrators.
#[utoipa::path(
    post,
    path = "/projects",
    tag = "projects",
    request_body = NewProject,
    responses(
        (status = 201, body = Project),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn create_project(
    State(shared): State<Arc<Shared>>,
    Admin(admin): Admin,
    Body(new): Body<NewProject>,
) -> Result<(StatusCode, Json<Project>), ApiError> {
    check_texts(Some(&new.name), Some(&new.description))?;
    check_time(new.qpu_seconds)?;
    let owner = shared.users.get_by_email(&new.owner_email).await?;
    if new.is_encrypted && owner.id != admin.id {
        let message = "only the owner of a project turns its encryption on";
        return Err(ApiError::Forbidden(message.to_owned()));
    }
    let mut project = shared
        .projects
        .create(
            new.name.trim(),
            &new.description,
            &owner.id,
            new.qpu_seconds,
        )
        .await?;
    if new.is_encrypted {
        project = shared.projects.await_encryption(&project.id).await?;
    }
    shared.note(&admin, "create-project", &project.id).await?;
    Shared::log_untold(shared.tell_members(&project.id).await);
    if owner.id != admin.id {
        Shared::log_untold(shared.tell_of_owning(&project).await);
    }
    Ok((StatusCode::CREATED, Json(project.into())))
}

/// Gets a project that one is a member of.
#[utoipa::path(
    get,
    path = "/projects/{id}",
    tag = "projects",
    params(("id" = String, Path)),
    responses((status = 200, body = Project), (status = 404, body = ErrorBody))
)]
pub async fn get_project(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<Json<Project>, ApiError> {
    Ok(Json(
        shared.projects.get_for(&caller.user, &id).await?.into(),
    ))
}

/// Gets the name of a project by its id, for whoever was given the id to ask to join it.
///
/// One that is closed, or that is a user's alone, is not found.
#[utoipa::path(
    get,
    path = "/projects/{id}/name",
    tag = "projects",
    params(("id" = String, Path)),
    responses((status = 200, body = ProjectName), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody))
)]
pub async fn get_project_name(
    State(shared): State<Arc<Shared>>,
    _: Caller,
    Path(id): Path<String>,
) -> Result<Json<ProjectName>, ApiError> {
    let name = shared.projects.get_name(&id).await?;
    Ok(Json(ProjectName { id, name }))
}

/// Changes a project. Its owner renames and transfers it, and an administrator changes the rest.
#[utoipa::path(
    patch,
    path = "/projects/{id}",
    tag = "projects",
    params(("id" = String, Path)),
    request_body = ProjectPatch,
    responses(
        (status = 200, body = Project),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn change_project(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
    Body(patch): Body<ProjectPatch>,
) -> Result<Json<Project>, ApiError> {
    let before = shared.projects.get_for(&caller.user, &id).await?;
    let is_for_admins = patch.is_active.is_some()
        || patch.is_pulse_allowed.is_some()
        || patch.added_qpu_seconds.is_some()
        || patch.added_file_bytes.is_some();
    if is_for_admins && !caller.user.is_admin {
        let message = "only an administrator may change its time, its storage, its pulses or whether it is active";
        return Err(ApiError::Forbidden(message.to_owned()));
    }
    check_texts(patch.name.as_deref(), patch.description.as_deref())?;
    check_time(patch.added_qpu_seconds.unwrap_or_default().abs())?;
    check_storage(patch.added_file_bytes.unwrap_or_default().saturating_abs())?;
    let change = ProjectChange {
        name: patch.name.map(|name| name.trim().to_owned()),
        description: patch.description,
        owner_id: patch.owner_id,
        is_active: patch.is_active,
        is_pulse_allowed: patch.is_pulse_allowed,
        added_qpu_seconds: patch.added_qpu_seconds,
        added_file_bytes: patch.added_file_bytes,
    };
    let project = shared.projects.change(&caller.user, &id, &change).await?;
    shared
        .note(&caller.user, "change-project", &format!("{id} {change:?}"))
        .await?;
    Shared::log_untold(shared.tell_members(&id).await);
    if project.owner_id != before.owner_id {
        Shared::log_untold(shared.tell_of_transfer(&project).await);
    }
    Ok(Json(project.into()))
}

/// Deletes a project, with its tokens. For its owner and administrators.
#[utoipa::path(
    delete,
    path = "/projects/{id}",
    tag = "projects",
    params(("id" = String, Path)),
    responses(
        (status = 204, description = "Deleted"),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn delete_project(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    shared.projects.get_to_delete(&caller.user, &id).await?;
    let members = shared.projects.list_members(&id).await?;
    shared.projects.delete(&id).await?;
    shared.empty_closed_jobs().await;
    let member_ids = members.into_iter().map(|user| user.id).collect();
    shared.watchers.tell_of_project(&id, member_ids);
    shared.note(&caller.user, "delete-project", &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Lists the members of a project that one is a member of, by email.
#[utoipa::path(
    get,
    path = "/projects/{id}/members",
    tag = "projects",
    params(("id" = String, Path)),
    responses((status = 200, body = Vec<Member>), (status = 404, body = ErrorBody))
)]
pub async fn list_members(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<Json<Vec<Member>>, ApiError> {
    shared.projects.get_for(&caller.user, &id).await?;
    let members = shared.projects.list_members(&id).await?;
    Ok(Json(members.into_iter().map(Member::from).collect()))
}

/// Adds a member to a project. For its owner.
#[utoipa::path(
    post,
    path = "/projects/{id}/members",
    tag = "projects",
    params(("id" = String, Path)),
    request_body = NewMember,
    responses((status = 201, body = Member), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody))
)]
pub async fn add_member(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
    Body(new): Body<NewMember>,
) -> Result<(StatusCode, Json<Member>), ApiError> {
    let project = shared.projects.get_owned(&caller.user, &id).await?;
    let user = shared.users.get_by_email(&new.email).await?;
    let is_new = !shared.projects.is_member(&id, &user.id).await?;
    shared.projects.add_member(&id, &user.id).await?;
    shared
        .note(&caller.user, "add-member", &format!("{id} {}", user.id))
        .await?;
    if is_new {
        Shared::log_untold(shared.tell_members(&id).await);
        Shared::log_untold(shared.tell_of_joining(&user.id, &project).await);
    }
    Ok((StatusCode::CREATED, Json(user.into())))
}

/// Takes a member out of a project, with their tokens for it. For its owner, and for the member.
///
/// The last one who can open an encrypted project stays, and confirms another member first.
#[utoipa::path(
    delete,
    path = "/projects/{id}/members/{user_id}",
    tag = "projects",
    params(("id" = String, Path), ("user_id" = String, Path)),
    responses(
        (status = 204, description = "Taken out"),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn remove_member(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((id, user_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let is_leaving = caller.user.id == user_id;
    let project = if is_leaving {
        shared.projects.get_for(&caller.user, &id).await?
    } else {
        shared.projects.get_owned(&caller.user, &id).await?
    };
    let was_member = shared.projects.is_member(&id, &user_id).await?;
    shared.projects.remove_member(&id, &user_id).await?;
    shared
        .note(&caller.user, "remove-member", &format!("{id} {user_id}"))
        .await?;
    if was_member {
        Shared::log_untold(shared.tell_members(&id).await);
        shared.watchers.tell_of_project(&id, vec![user_id.clone()]);
    }
    if was_member && !is_leaving {
        Shared::log_untold(shared.tell_of_leaving(&user_id, &project).await);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Refuses a name or a description that is too long, or no name.
pub(super) fn check_texts(name: Option<&str>, description: Option<&str>) -> Result<(), ApiError> {
    if let Some(name) = name {
        check_length("name", name, MAX_NAME)?;
    }
    check_max_length(
        "description",
        description.unwrap_or_default(),
        MAX_DESCRIPTION,
    )
}

/// Refuses more storage than a project can get at once.
pub(super) fn check_storage(bytes: i64) -> Result<(), ApiError> {
    if (0..=MAX_FILE_BYTES).contains(&bytes) {
        return Ok(());
    }
    Err(ApiError::Invalid(format!(
        "a project gets from 0 to {MAX_FILE_BYTES} bytes at a time"
    )))
}

/// Refuses what is no time that a project can get.
pub(super) fn check_time(seconds: f64) -> Result<(), ApiError> {
    if (0.0..=MAX_QPU_SECONDS).contains(&seconds) {
        return Ok(());
    }
    Err(ApiError::Invalid(format!(
        "a project gets from 0 to {MAX_QPU_SECONDS} seconds at a time"
    )))
}
