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

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::Shared;
use super::body::Body;
use super::caller::{BrowserSession, Caller, SignedIn};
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

impl From<accounts::Encryption> for Encryption {
    fn from(encryption: accounts::Encryption) -> Self {
        Self {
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
                if project.is_renewed() {
                    Self::log_untold(self.tell_members(project_id).await);
                }
                Ok(project)
            }
        }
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
    Ok(Json(encryption.into()))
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
