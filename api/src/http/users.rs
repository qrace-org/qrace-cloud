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

//! The people who use the cloud.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::Shared;
use super::body::Body;
use super::caller::{Admin, Caller};
use super::page::{Page, Part};
use crate::error::{ApiError, ErrorBody};
use crate::services::accounts;
use crate::services::accounts::UserChange;

/// A person who uses the cloud.
#[derive(Debug, Serialize, ToSchema)]
pub struct User {
    id: String,
    email: String,
    /// Whether they may do everything.
    is_admin: bool,
    /// Whether they may do anything.
    is_active: bool,
    /// Whether the statistics tell which jobs are of the same user, for theirs.
    is_in_statistics: bool,
    created_at: DateTime<Utc>,
    /// When they were last here, to the hour.
    last_active_at: DateTime<Utc>,
    /// The names of the devices that they may calibrate.
    may_calibrate: Vec<String>,
}

impl User {
    /// The user, as the API shows them.
    fn new(user: accounts::User, may_calibrate: Vec<String>) -> Self {
        Self {
            id: user.id,
            email: user.email,
            is_admin: user.is_admin,
            is_active: user.is_active,
            is_in_statistics: user.is_in_statistics,
            created_at: user.created_at,
            last_active_at: user.last_active_at,
            may_calibrate,
        }
    }
}

/// What to change of a user. What is left out stays.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UserPatch {
    is_admin: Option<bool>,
    is_active: Option<bool>,
}

/// Which users to list.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Search {
    /// A part of the email.
    #[serde(default)]
    email: String,
}

/// Says who is asking.
#[utoipa::path(
    get,
    path = "/me",
    tag = "users",
    responses((status = 200, body = User), (status = 401, body = ErrorBody))
)]
pub async fn get_me(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
) -> Result<Json<User>, ApiError> {
    Ok(Json(shared.show_user(caller.user).await?))
}

/// Lists the users, by email. For administrators.
#[utoipa::path(
    get,
    path = "/users",
    tag = "users",
    params(Search, Part),
    responses((status = 200, body = Page<User>), (status = 403, body = ErrorBody))
)]
pub async fn list_users(
    State(shared): State<Arc<Shared>>,
    _: Admin,
    Query(search): Query<Search>,
    part: Part,
) -> Result<Json<Page<User>>, ApiError> {
    let users = shared.users.list(&search.email, part.skip, part.limit);
    let users = shared.show_users(users.await?).await?;
    Ok(Json(part.hold::<User, User>(users)))
}

/// Changes what a user may do. For administrators.
#[utoipa::path(
    patch,
    path = "/users/{id}",
    tag = "users",
    params(("id" = String, Path)),
    request_body = UserPatch,
    responses(
        (status = 200, body = User),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn change_user(
    State(shared): State<Arc<Shared>>,
    Admin(admin): Admin,
    Path(id): Path<String>,
    Body(patch): Body<UserPatch>,
) -> Result<Json<User>, ApiError> {
    let change = UserChange {
        is_admin: patch.is_admin,
        is_active: patch.is_active,
    };
    let user = shared.users.change(&id, &change).await?;
    shared
        .note(&admin, "change-user", &format!("{id} {change:?}"))
        .await?;
    Ok(Json(shared.show_user(user).await?))
}

impl Shared {
    /// A user as the API shows them, with the devices that they may calibrate.
    pub(super) async fn show_user(&self, user: accounts::User) -> Result<User, ApiError> {
        let mut devices = self.calibrators.list_devices(&[&user.id]).await?;
        let may_calibrate = devices.remove(&user.id).unwrap_or_default();
        Ok(User::new(user, may_calibrate))
    }

    /// Users as the API shows them, each with the devices that they may calibrate.
    async fn show_users(&self, users: Vec<accounts::User>) -> Result<Vec<User>, ApiError> {
        let ids: Vec<&str> = users.iter().map(|user| user.id.as_str()).collect();
        let mut devices = self.calibrators.list_devices(&ids).await?;
        let users = users.into_iter().map(|user| {
            let may_calibrate = devices.remove(&user.id).unwrap_or_default();
            User::new(user, may_calibrate)
        });
        Ok(users.collect())
    }
}
