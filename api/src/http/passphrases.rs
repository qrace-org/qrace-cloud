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

//! The passphrase of a user, which opens what is encrypted for them. In a browser only.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::Shared;
use super::body::Body;
use super::caller::{Browser, BrowserSession};
use crate::error::{ApiError, ErrorBody};
use crate::limiter::Turn;
use crate::services::accounts;

/// What a browser may know of its user's passphrase.
#[derive(Debug, Serialize, ToSchema)]
pub struct PassphraseState {
    /// Whether they have one.
    is_set: bool,
    /// Whether it was given in this browser since that signed in.
    is_unlocked: bool,
}

impl From<accounts::PassphraseState> for PassphraseState {
    fn from(state: accounts::PassphraseState) -> Self {
        Self {
            is_set: state.is_set,
            is_unlocked: state.is_unlocked,
        }
    }
}

/// A passphrase.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Passphrase {
    /// From 15 to 1000 characters, if it is a new one.
    passphrase: String,
}

/// Another passphrase in place of the one that a user has.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PassphraseChange {
    /// The one they have.
    current: String,
    /// The new one, from 15 to 1000 characters.
    passphrase: String,
}

/// Another passphrase in place of one that is lost.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Recovery {
    /// In capitals or not, with or without what stands between its groups.
    recovery_code: String,
    /// The new one, from 15 to 1000 characters.
    passphrase: String,
}

/// What opens the keys of a user in place of their passphrase, once.
#[derive(Serialize, ToSchema)]
pub struct RecoveryCode {
    /// It is shown this once, as the cloud does not keep it.
    recovery_code: String,
}

/// Tells whether one has a passphrase, and has given it in this browser.
#[utoipa::path(
    get,
    path = "/me/passphrase",
    tag = "passphrase",
    responses(
        (status = 200, body = PassphraseState),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
    )
)]
pub async fn get_passphrase(
    State(shared): State<Arc<Shared>>,
    session: BrowserSession,
) -> Result<Json<PassphraseState>, ApiError> {
    let state = shared
        .keys
        .get_state(&session.user.id, &session.secret)
        .await?;
    Ok(Json(state.into()))
}

/// Sets one's first passphrase, and gives the recovery code for it.
#[utoipa::path(
    post,
    path = "/me/passphrase",
    tag = "passphrase",
    request_body = Passphrase,
    responses(
        (status = 201, body = RecoveryCode),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn set_passphrase(
    State(shared): State<Arc<Shared>>,
    BrowserSession { user, secret }: BrowserSession,
    Body(new): Body<Passphrase>,
) -> Result<(StatusCode, Json<RecoveryCode>), ApiError> {
    let _turn = shared.take_passphrase_turn(&user.id)?;
    let recovery_code = shared
        .keys
        .set_passphrase(&user.id, &secret, &new.passphrase)
        .await?;
    shared.note(&user, "set-passphrase", &user.id).await?;
    shared.tell_of_keys(&user.id).await?;
    Ok((StatusCode::CREATED, Json(RecoveryCode { recovery_code })))
}

/// Changes one's passphrase. The recovery code stays, and other browsers ask for the new passphrase.
#[utoipa::path(
    put,
    path = "/me/passphrase",
    tag = "passphrase",
    request_body = PassphraseChange,
    responses(
        (status = 204, description = "Changed"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn change_passphrase(
    State(shared): State<Arc<Shared>>,
    BrowserSession { user, secret }: BrowserSession,
    Body(change): Body<PassphraseChange>,
) -> Result<StatusCode, ApiError> {
    let _turn = shared.take_passphrase_turn(&user.id)?;
    shared
        .keys
        .change_passphrase(&user.id, &secret, &change.current, &change.passphrase)
        .await?;
    shared.note(&user, "change-passphrase", &user.id).await?;
    shared.tell_of_keys(&user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes one's passphrase and one's keys, as for somebody who has lost the recovery code too. What only they opened is lost. It is refused
/// while nobody else can open a project that has other members.
#[utoipa::path(
    delete,
    path = "/me/passphrase",
    tag = "passphrase",
    responses(
        (status = 204, description = "Deleted"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn delete_passphrase(
    State(shared): State<Arc<Shared>>,
    Browser(user): Browser,
) -> Result<StatusCode, ApiError> {
    shared.keys.delete_passphrase(&user.id).await?;
    shared.note(&user, "delete-passphrase", &user.id).await?;
    shared.tell_of_keys(&user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Takes one's passphrase in this browser, which then opens what is encrypted until it is signed out.
#[utoipa::path(
    post,
    path = "/me/passphrase/unlock",
    tag = "passphrase",
    request_body = Passphrase,
    responses(
        (status = 204, description = "Unlocked"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn unlock(
    State(shared): State<Arc<Shared>>,
    BrowserSession { user, secret }: BrowserSession,
    Body(given): Body<Passphrase>,
) -> Result<StatusCode, ApiError> {
    let _turn = shared.take_passphrase_turn(&user.id)?;
    shared
        .keys
        .unlock(&user.id, &secret, &given.passphrase)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sets another passphrase with the recovery code, in place of one that is lost. It gives the next code, as that one is used up.
#[utoipa::path(
    post,
    path = "/me/passphrase/recovery",
    tag = "passphrase",
    request_body = Recovery,
    responses(
        (status = 200, body = RecoveryCode),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn recover(
    State(shared): State<Arc<Shared>>,
    BrowserSession { user, secret }: BrowserSession,
    Body(recovery): Body<Recovery>,
) -> Result<Json<RecoveryCode>, ApiError> {
    let _turn = shared.take_passphrase_turn(&user.id)?;
    let (code, passphrase) = (&recovery.recovery_code, &recovery.passphrase);
    let recovery_code = shared
        .keys
        .recover(&user.id, &secret, code, passphrase)
        .await?;
    shared.note(&user, "recover-passphrase", &user.id).await?;
    shared.tell_of_keys(&user.id).await?;
    Ok(Json(RecoveryCode { recovery_code }))
}

/// Gives another recovery code for one's passphrase. The one before opens nothing then.
#[utoipa::path(
    post,
    path = "/me/passphrase/recovery-code",
    tag = "passphrase",
    request_body = Passphrase,
    responses(
        (status = 200, body = RecoveryCode),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn renew_recovery_code(
    State(shared): State<Arc<Shared>>,
    Browser(user): Browser,
    Body(given): Body<Passphrase>,
) -> Result<Json<RecoveryCode>, ApiError> {
    let _turn = shared.take_passphrase_turn(&user.id)?;
    let recovery_code = shared
        .keys
        .renew_recovery_code(&user.id, &given.passphrase)
        .await?;
    shared.note(&user, "renew-recovery-code", &user.id).await?;
    Ok(Json(RecoveryCode { recovery_code }))
}

impl Shared {
    /// Tells the members of a user's encrypted projects who look that the user has other keys, or that their other
    /// browsers are locked.
    async fn tell_of_keys(&self, user_id: &str) -> Result<(), ApiError> {
        for project in self.projects.list(Some(user_id), 0, i64::MAX).await? {
            if project.is_encrypted {
                Self::log_untold(self.tell_members(&project.id).await);
            }
        }
        Ok(())
    }

    /// Lets a user have one passphrase looked at at a time, as each takes the cloud's time and memory.
    fn take_passphrase_turn(&self, user_id: &str) -> Result<Turn<'_>, ApiError> {
        self.passphrases
            .take(user_id)
            .ok_or(ApiError::TooMany(Duration::ZERO))
    }
}
