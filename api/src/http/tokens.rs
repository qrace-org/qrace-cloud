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

//! Tokens, which programs show.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::Shared;
use super::body::{Body, check_length};
use super::caller::{BrowserSession, Caller};
use super::page::{Page, Part};
use crate::error::{ApiError, ErrorBody};
use crate::services::accounts;

const MAX_TITLE: usize = 100;

/// A token, without its secret.
#[derive(Debug, Serialize, ToSchema)]
pub struct Token {
    id: String,
    title: String,
    /// The project it runs jobs for. Without one it does what its user may do, and its jobs name their project.
    project_id: Option<String>,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

impl From<accounts::Token> for Token {
    fn from(token: accounts::Token) -> Self {
        Self {
            id: token.id,
            title: token.title,
            project_id: token.project_id,
            created_at: token.created_at,
            expires_at: token.expires_at,
        }
    }
}

/// A token to be.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewToken {
    /// What it is for, as "my laptop".
    title: String,
    /// The project it is to run jobs for.
    project_id: Option<String>,
    /// After how many days it ends.
    days: u32,
}

/// A token, with the secret that is shown this once.
#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedToken {
    #[serde(flatten)]
    token: Token,
    /// What a program is to show.
    secret: String,
}

/// What the cloud allows in a token.
#[derive(Debug, Serialize, ToSchema)]
pub struct TokenRules {
    /// The most days that one may live.
    max_days: u32,
}

/// Gets what the cloud allows in a token.
#[utoipa::path(
    get,
    path = "/token-rules",
    tag = "tokens",
    responses((status = 200, body = TokenRules), (status = 401, body = ErrorBody))
)]
pub async fn get_token_rules(State(shared): State<Arc<Shared>>, _: Caller) -> Json<TokenRules> {
    Json(TokenRules {
        max_days: shared.config.accounts.max_token_days,
    })
}

/// Lists one's tokens, the newest first.
#[utoipa::path(
    get,
    path = "/tokens",
    tag = "tokens",
    params(Part),
    responses((status = 200, body = Page<Token>), (status = 401, body = ErrorBody))
)]
pub async fn list_tokens(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    part: Part,
) -> Result<Json<Page<Token>>, ApiError> {
    Ok(Json(
        part.hold(
            shared
                .tokens
                .list(&caller.user, part.skip, part.limit)
                .await?,
        ),
    ))
}

/// Creates a token, and shows its secret this once. In a browser only, so that a token that is stolen makes no others. One for an
/// encrypted project takes a browser that opens the project.
#[utoipa::path(
    post,
    path = "/tokens",
    tag = "tokens",
    request_body = NewToken,
    responses(
        (status = 201, body = CreatedToken),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 423, body = ErrorBody),
    )
)]
pub async fn create_token(
    State(shared): State<Arc<Shared>>,
    session: BrowserSession,
    Body(new): Body<NewToken>,
) -> Result<(StatusCode, Json<CreatedToken>), ApiError> {
    check_length("title", &new.title, MAX_TITLE)?;
    let max_days = shared.config.accounts.max_token_days;
    if !(1..=max_days).contains(&new.days) {
        return Err(ApiError::Invalid(format!(
            "a token lives from 1 to {max_days} days"
        )));
    }
    let lifetime = TimeDelta::days(new.days.into());
    let (user, project_id) = (&session.user, new.project_id.as_deref());
    let pair = match project_id {
        Some(_) => shared.open_own_keys(&session).await?,
        None => None,
    };
    let (token, secret) = shared
        .tokens
        .create(user, project_id, pair.as_ref(), &new.title, lifetime)
        .await?;
    shared.note(user, "create-token", &token.id).await?;
    Ok((
        StatusCode::CREATED,
        Json(CreatedToken {
            token: token.into(),
            secret,
        }),
    ))
}

/// Deletes one of one's tokens, which ends it at once.
#[utoipa::path(
    delete,
    path = "/tokens/{id}",
    tag = "tokens",
    params(("id" = String, Path)),
    responses((status = 204, description = "Deleted"), (status = 404, body = ErrorBody))
)]
pub async fn delete_token(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    shared.tokens.delete(&caller.user, &id).await?;
    shared.note(&caller.user, "delete-token", &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
