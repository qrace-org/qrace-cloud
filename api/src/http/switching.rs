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

//! Turning the encryption of a project on and off. For its owner, in a browser only.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use utoipa::ToSchema;

use super::Shared;
use super::body::Body;
use super::caller::BrowserSession;
use crate::error::{ApiError, ErrorBody};
use crate::libs::db::DbError;
use crate::services::accounts::{Conversion, Member};

/// How often the jobs of a project are written in the clear before it has to do without new ones.
const MAX_ROUNDS: usize = 3;

/// Whether only the members of a project can open what is in it.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EncryptionChange {
    is_encrypted: bool,
}

/// Encrypts a project with all that is in it, or stores it in the clear again. For its owner.
///
/// No job of the project may wait or run, nor a device still have what one measured. If it is encrypted, only its owner opens it until
/// they have confirmed the other members. Its jobs are encrypted one after the other, and its devices delete what they have of them as
/// soon as each is online. Tokens that were made before do not open it.
#[utoipa::path(
    put,
    path = "/projects/{id}/encryption",
    tag = "encryption",
    params(("id" = String, Path, description = "The id of the project")),
    request_body = EncryptionChange,
    responses(
        (status = 204, description = "Changed"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn set_encryption(
    State(shared): State<Arc<Shared>>,
    session: BrowserSession,
    Path(project_id): Path<String>,
    Body(change): Body<EncryptionChange>,
) -> Result<StatusCode, ApiError> {
    let project = shared
        .projects
        .get_owned(&session.user, &project_id)
        .await?;
    let pair = shared.open_own_keys(&session).await?;
    let is_encrypted = change.is_encrypted;
    // In a task of its own, so that it comes to its end even if the one who asked does not wait.
    let changing = tokio::spawn(async move {
        let _turn = shared.courier.take_conversion_turn(&project.id).await;
        let user = &session.user;
        let member = Member {
            project_id: &project.id,
            user_id: &user.id,
            token_id: None,
            pair: pair.as_ref(),
        };
        if is_encrypted {
            shared.encrypt_project(member).await?;
        } else {
            let decrypted = shared.decrypt_project(member).await;
            if decrypted.is_err() {
                // The jobs that are in the clear by now are encrypted again.
                shared.courier.look_again(&project.id);
            }
            decrypted?;
        }
        let action = if is_encrypted {
            "encrypt-project"
        } else {
            "decrypt-project"
        };
        shared.note(user, action, &project.id).await?;
        Shared::log_untold(shared.tell_members(&project.id).await);
        Shared::log_untold(shared.tell_of_encryption(&project, is_encrypted).await);
        Ok(StatusCode::NO_CONTENT)
    });
    changing.await.expect("a change does not panic")
}

impl Shared {
    /// Encrypts the files of a project. Its jobs follow once somebody opens it.
    async fn encrypt_project(&self, member: Member<'_>) -> Result<(), ApiError> {
        let mut conversion = self.project_keys.begin_encryption(member).await?;
        self.jobs
            .check_all_kept(&mut conversion.transaction, member.project_id)
            .await?;
        self.jobs.note_clear_copies(&mut conversion).await?;
        self.files.convert(&mut conversion).await?;
        hide_paths(&mut conversion).await?;
        let Conversion {
            transaction, after, ..
        } = conversion;
        transaction.commit().await.map_err(DbError::from)?;
        // It may have been looked after when it was encrypted before.
        self.courier.look_again(after.id());
        self.courier.look_after(&after);
        Ok(())
    }

    /// Writes all that a project has in the clear: its jobs one by one, and then the rest at once.
    async fn decrypt_project(&self, member: Member<'_>) -> Result<(), ApiError> {
        for _ in 0..MAX_ROUNDS {
            let project = self.project_keys.open(member).await?;
            self.check_all_kept(member.project_id).await?;
            self.courier.decrypt_jobs(&project).await?;
            let mut conversion = self.project_keys.begin_decryption(member).await?;
            let connection = &mut conversion.transaction;
            self.jobs
                .check_all_kept(connection, member.project_id)
                .await?;
            let encrypted = self.jobs.list_encrypted(connection, member.project_id);
            if encrypted.await?.is_empty() {
                self.files.convert(&mut conversion).await?;
                conversion
                    .transaction
                    .commit()
                    .await
                    .map_err(DbError::from)?;
                return Ok(());
            }
        }
        let message = "the project gets new jobs all the time: try again once nobody runs any";
        Err(ApiError::Conflict(message.to_owned()))
    }

    async fn check_all_kept(&self, project_id: &str) -> Result<(), ApiError> {
        let mut connection = self.db.pool().acquire().await.map_err(DbError::from)?;
        Ok(self
            .jobs
            .check_all_kept(&mut connection, project_id)
            .await?)
    }
}

/// Takes the paths of deleted files of a project out of the audit, as nobody but its members may read them from now on.
async fn hide_paths(conversion: &mut Conversion) -> Result<(), ApiError> {
    let project_id = conversion.after.id();
    sqlx::query(
        "UPDATE audit SET subject = $1 WHERE action IN ('delete-file', 'delete-folder') AND subject LIKE $2",
    )
    .bind(format!("{project_id} (encrypted)"))
    .bind(format!("{project_id} %"))
    .execute(&mut *conversion.transaction)
    .await
    .map_err(DbError::from)?;
    Ok(())
}
