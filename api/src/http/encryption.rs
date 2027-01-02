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

//! How a project is encrypted, and who can open it. For its members, in a browser only.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::Shared;
use super::body::Body;
use super::caller::{Admin, BrowserSession, Caller, SignedIn};
use crate::error::{ApiError, ErrorBody};
use crate::libs::crypto::KeyPair;
use crate::services::accounts::{self, Member, OpenProject};

/// How a project is encrypted, as one of its members sees it.
#[derive(Debug, Serialize, ToSchema)]
pub struct Encryption {
    is_encrypted: bool,
    /// Why one cannot open what is in it. Left out if one can.
    #[serde(skip_serializing_if = "Option::is_none")]
    obstacle: Option<Obstacle>,
    /// The code of one's own key, for another member to compare it with what they see. Only while one waits for that.
    #[serde(skip_serializing_if = "Option::is_none")]
    own_code: Option<String>,
    /// The code of the project's key, for a new member to compare it with what another one sees.
    #[serde(skip_serializing_if = "Option::is_none")]
    project_code: Option<String>,
    /// The members who wait until one confirms their key. Empty if one cannot open the project.
    waiting: Vec<WaitingMember>,
    /// The devices that have another computer than when the project last sent them jobs. They get none until a member accepts that.
    /// Empty if one cannot open the project.
    changed_devices: Vec<ChangedDevice>,
    /// The devices that still have jobs from before the project was encrypted. Each deletes them as soon as it is online.
    devices_with_copies: Vec<String>,
}

/// A device that has another computer than the one that a project knows.
#[derive(Debug, Serialize, ToSchema)]
pub struct ChangedDevice {
    /// The name of the device.
    device: String,
    /// The fingerprint of the key of its runner now, which whoever runs the device can tell.
    fingerprint: String,
}

/// The computer of a device that one accepts.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AcceptedDevice {
    /// The fingerprint that one was shown.
    fingerprint: String,
}

/// What keeps a member from opening an encrypted project.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Obstacle {
    /// One asks with a token that was not made for the project, or not since it is encrypted.
    Program,
    /// One has no passphrase.
    NoPassphrase,
    /// One has not given one's passphrase in this browser.
    Locked,
    /// No other member has confirmed one's key yet.
    Unconfirmed,
    /// One has not compared the code of the project's key yet.
    Unaccepted,
    /// Its owner has not opened it since it was created, which makes its key.
    Unopened,
}

/// A member who cannot open an encrypted project until another one confirms their key.
#[derive(Debug, Serialize, ToSchema)]
pub struct WaitingMember {
    user_id: String,
    email: String,
    /// The code of their key. Left out until they have a passphrase.
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
}

/// A code that one has compared with another member, by telephone or side by side.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ComparedCode {
    /// In capitals or not, with or without what stands between its groups.
    code: String,
}

/// An encrypted project that only oneself can open.
#[derive(Debug, Serialize, ToSchema)]
pub struct LostProject {
    id: String,
    name: String,
    /// Whether it has other members, who would lose it too. One of them has to be confirmed before one deletes one's passphrase.
    has_others: bool,
}

impl Encryption {
    fn new(
        encryption: accounts::Encryption,
        changed_devices: Vec<ChangedDevice>,
        devices_with_copies: Vec<String>,
    ) -> Self {
        Self {
            changed_devices,
            devices_with_copies,
            is_encrypted: encryption.is_encrypted,
            obstacle: encryption.obstacle.map(Obstacle::from),
            own_code: encryption.own_code,
            project_code: encryption.project_code,
            waiting: encryption
                .waiting
                .into_iter()
                .map(WaitingMember::from)
                .collect(),
        }
    }
}

impl From<accounts::Obstacle> for Obstacle {
    fn from(obstacle: accounts::Obstacle) -> Self {
        match obstacle {
            accounts::Obstacle::Program => Self::Program,
            accounts::Obstacle::NoPassphrase => Self::NoPassphrase,
            accounts::Obstacle::Locked => Self::Locked,
            accounts::Obstacle::Unconfirmed => Self::Unconfirmed,
            accounts::Obstacle::Unaccepted => Self::Unaccepted,
            accounts::Obstacle::Unopened => Self::Unopened,
        }
    }
}

impl From<accounts::LostProject> for LostProject {
    fn from(project: accounts::LostProject) -> Self {
        Self {
            id: project.id,
            name: project.name,
            has_others: project.has_others,
        }
    }
}

impl From<accounts::WaitingMember> for WaitingMember {
    fn from(member: accounts::WaitingMember) -> Self {
        Self {
            user_id: member.user_id,
            email: member.email,
            code: member.code,
        }
    }
}

impl Shared {
    /// Lists the encrypted projects with other members that only a user can open.
    pub(super) async fn list_lost_to_others(
        &self,
        user_id: &str,
    ) -> Result<Vec<accounts::LostProject>, ApiError> {
        let mut lost = self.project_keys.list_only_opened_by(user_id).await?;
        lost.retain(|project| project.has_others);
        Ok(lost)
    }

    /// Opens a project for a member. Whoever is none is refused, also an administrator: what is in it is not for them.
    pub(super) async fn open_project(
        &self,
        caller: &Caller,
        project_id: &str,
    ) -> Result<OpenProject, ApiError> {
        self.open_project_of_jobs(&caller.clone().into(), project_id)
            .await
    }

    /// Opens a project as [`Shared::open_project`] does, also for a program with a token that was made for it.
    pub(super) async fn open_project_of_jobs(
        &self,
        caller: &SignedIn,
        project_id: &str,
    ) -> Result<OpenProject, ApiError> {
        let pair = match (&caller.session, &caller.token) {
            (Some(session), _) => self.keys.open_in_session(session.show()).await?,
            (None, Some(token)) => {
                let secret = token.secret.show();
                self.keys.open_with_token(secret).await?
            }
            (None, None) => None,
        };
        let member = Member {
            project_id,
            user_id: &caller.user.id,
            token_id: caller.token.as_ref().map(|token| token.id.as_str()),
            pair: pair.as_ref(),
        };
        match self.project_keys.open(member).await {
            Err(accounts::AccountError::Closed(_)) if caller.session.is_none() => {
                Err(ApiError::Locked(accounts::Obstacle::Program.describe()))
            }
            opened => {
                let project = opened?;
                self.courier.look_after(&project);
                if project.is_renewed() {
                    Self::log_untold(self.tell_members(project_id).await);
                }
                Ok(project)
            }
        }
    }

    /// The devices whose runner is not the one of the fingerprint, as far as they have a link.
    fn find_changed_devices(&self, runners: &BTreeMap<String, String>) -> Vec<ChangedDevice> {
        let find_change = |(device, known): (&String, &String)| {
            let runner = self.links.find_runner(device)?;
            (runner.fingerprint != *known).then(|| ChangedDevice {
                device: device.clone(),
                fingerprint: runner.fingerprint,
            })
        };
        runners.iter().filter_map(find_change).collect()
    }

    /// The keys of who is in a browser, if they have given their passphrase there.
    pub(super) async fn open_own_keys(
        &self,
        session: &BrowserSession,
    ) -> Result<Option<KeyPair>, ApiError> {
        Ok(self.keys.open_in_session(&session.secret).await?)
    }
}

/// Tells how a project is encrypted, and what one still has to do to open it.
#[utoipa::path(
    get,
    path = "/projects/{id}/encryption",
    tag = "encryption",
    params(("id" = String, Path, description = "The id of the project")),
    responses(
        (status = 200, body = Encryption),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn get_encryption(
    State(shared): State<Arc<Shared>>,
    session: BrowserSession,
    Path(project_id): Path<String>,
) -> Result<Json<Encryption>, ApiError> {
    let pair = shared.open_own_keys(&session).await?;
    let member = Member {
        project_id: &project_id,
        user_id: &session.user.id,
        token_id: None,
        pair: pair.as_ref(),
    };
    let encryption = shared.project_keys.describe(member).await?;
    if encryption.is_renewed {
        Shared::log_untold(shared.tell_members(&project_id).await);
    }
    let changed_devices = shared.find_changed_devices(&encryption.runners);
    let devices_with_copies = shared.clear_copies.list_devices(&project_id).await?;
    Ok(Json(Encryption::new(
        encryption,
        changed_devices,
        devices_with_copies,
    )))
}

/// Gives a new member what opens an encrypted project, once one has compared the code of their key with them.
#[utoipa::path(
    put,
    path = "/projects/{id}/encryption/members/{user_id}",
    tag = "encryption",
    params(("id" = String, Path, description = "The id of the project"), ("user_id" = String, Path)),
    request_body = ComparedCode,
    responses(
        (status = 204, description = "Confirmed"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn confirm_member(
    State(shared): State<Arc<Shared>>,
    session: BrowserSession,
    Path((project_id, user_id)): Path<(String, String)>,
    Body(compared): Body<ComparedCode>,
) -> Result<StatusCode, ApiError> {
    let pair = shared.open_own_keys(&session).await?;
    let member = Member {
        project_id: &project_id,
        user_id: &session.user.id,
        token_id: None,
        pair: pair.as_ref(),
    };
    shared
        .project_keys
        .confirm(member, &user_id, &compared.code)
        .await?;
    let subject = format!("{project_id} {user_id}");
    shared
        .note(&session.user, "confirm-member", &subject)
        .await?;
    Shared::log_untold(shared.tell_members(&project_id).await);
    Ok(StatusCode::NO_CONTENT)
}

/// Takes what opens an encrypted project, once one has compared the code of its key with another member.
#[utoipa::path(
    put,
    path = "/projects/{id}/encryption/key",
    tag = "encryption",
    params(("id" = String, Path, description = "The id of the project")),
    request_body = ComparedCode,
    responses(
        (status = 204, description = "Taken"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn accept_key(
    State(shared): State<Arc<Shared>>,
    session: BrowserSession,
    Path(project_id): Path<String>,
    Body(compared): Body<ComparedCode>,
) -> Result<StatusCode, ApiError> {
    let pair = shared.open_own_keys(&session).await?;
    let member = Member {
        project_id: &project_id,
        user_id: &session.user.id,
        token_id: None,
        pair: pair.as_ref(),
    };
    shared.project_keys.accept(member, &compared.code).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Accepts that a device has another computer, so that the project sends it jobs again. One compares the fingerprint with whoever runs
/// the device.
#[utoipa::path(
    put,
    path = "/projects/{id}/encryption/devices/{device}",
    tag = "encryption",
    params(
        ("id" = String, Path, description = "The id of the project"),
        ("device" = String, Path, description = "The name of the device"),
    ),
    request_body = AcceptedDevice,
    responses(
        (status = 204, description = "Accepted"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn accept_device(
    State(shared): State<Arc<Shared>>,
    session: BrowserSession,
    Path((project_id, device)): Path<(String, String)>,
    Body(accepted): Body<AcceptedDevice>,
) -> Result<StatusCode, ApiError> {
    let signed_in = SignedIn::from(session);
    let project = shared.open_project_of_jobs(&signed_in, &project_id).await?;
    let runner = shared.courier.find_runner(&device)?;
    if runner.fingerprint != accepted.fingerprint {
        return Err(ApiError::Conflict(
            "the device has another computer now: look at its fingerprint again".to_owned(),
        ));
    }
    shared
        .project_keys
        .accept_runner(&project, &device, &runner.fingerprint)
        .await?;
    let subject = format!("{project_id} {device}");
    shared
        .note(&signed_in.user, "accept-device", &subject)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Lists the encrypted projects that only oneself can open, and nobody any more without one's account or passphrase.
#[utoipa::path(
    get,
    path = "/me/lost-projects",
    tag = "encryption",
    responses((status = 200, body = Vec<LostProject>), (status = 401, body = ErrorBody))
)]
pub async fn list_lost_projects(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
) -> Result<Json<Vec<LostProject>>, ApiError> {
    let projects = shared
        .project_keys
        .list_only_opened_by(&caller.user.id)
        .await?;
    Ok(Json(projects.into_iter().map(LostProject::from).collect()))
}

/// Lists the encrypted projects that only a user can open, whose other members lose them if that user is deleted. For administrators.
#[utoipa::path(
    get,
    path = "/users/{id}/lost-projects",
    tag = "encryption",
    params(("id" = String, Path)),
    responses((status = 200, body = Vec<LostProject>), (status = 403, body = ErrorBody))
)]
pub async fn list_projects_lost_with(
    State(shared): State<Arc<Shared>>,
    _: Admin,
    Path(id): Path<String>,
) -> Result<Json<Vec<LostProject>>, ApiError> {
    let lost = shared.list_lost_to_others(&id).await?;
    Ok(Json(lost.into_iter().map(LostProject::from).collect()))
}

/// Why something encrypted is missing in what a user gets with other things, which are not to be missing for it. An error that has
/// nothing to do with that stays one.
pub(super) fn explain_locked(error: ApiError) -> Result<String, ApiError> {
    match error {
        ApiError::Locked(reason) => Ok(reason.to_owned()),
        ApiError::Gone(reason) => Ok(reason),
        ApiError::Broken(_) => {
            tracing::error!("{error}");
            Ok("it cannot be decrypted: ask an administrator to read the log".to_owned())
        }
        error => Err(error),
    }
}
