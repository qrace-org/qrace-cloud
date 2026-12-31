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

//! What the cloud tells its users.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::Shared;
use super::body::{Body, check_length};
use super::caller::{Admin, Caller};
use super::page::{Page, Part};
use crate::error::{ApiError, ErrorBody};
use crate::services::notices;
use crate::services::notices::NewNotice;

const MAX_TITLE: usize = 200;
const MAX_BODY: usize = 5000;
const MAX_EMAILS: usize = 100;

/// What a notice is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum NoticeKind {
    /// Someone asks for something that one decides on.
    Request,
    /// What one asked for is granted, or is not.
    Decision,
    /// One is in a project now, or no longer, or owns it.
    Membership,
    /// A project of one's own has little time left, or none.
    Time,
    /// One's account is about to be erased.
    Account,
    /// An administrator has something to say.
    Announcement,
}

/// How much a notice matters.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    #[default]
    Info,
    Warning,
    Critical,
}

/// What one is told.
#[derive(Debug, Serialize, ToSchema)]
pub struct Notice {
    id: String,
    kind: NoticeKind,
    severity: Severity,
    title: String,
    /// Plain text.
    body: String,
    /// The request it tells of.
    request_id: Option<String>,
    /// Whom it is for. Nothing if it is for everyone.
    user_id: Option<String>,
    is_for_everyone: bool,
    is_read: bool,
    starts_at: DateTime<Utc>,
    ends_at: Option<DateTime<Utc>>,
}

/// An announcement to be.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewAnnouncement {
    title: String,
    body: String,
    #[serde(default)]
    severity: Severity,
    /// The users it is for, who get it by mail too. Without any, it is for everyone who looks at the cloud's pages.
    #[serde(default)]
    emails: Vec<String>,
    /// Now, without it.
    starts_at: Option<DateTime<Utc>>,
    /// When to show it no more.
    ends_at: Option<DateTime<Utc>>,
}

/// Which mail one gets.
#[derive(Debug, Serialize, ToSchema)]
pub struct Mail {
    /// Whether the cloud sends mail at all.
    is_sent: bool,
    /// The kinds of notices that one wants no mail of.
    refused: Vec<NoticeKind>,
}

/// Which mail one wants.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MailChoice {
    /// The kinds of notices that one wants no mail of. That one's account is about to be erased is mailed in any case.
    refused: Vec<NoticeKind>,
}

/// Which notices to list.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct NoticeQuery {
    /// Only those that one has not read.
    #[serde(default)]
    unread: bool,
    /// All that administrators have announced, to whomever, also what is for later or over. For administrators.
    #[serde(default)]
    all: bool,
}

/// Lists what one is told, the newest first.
#[utoipa::path(
    get,
    path = "/notices",
    tag = "notices",
    params(NoticeQuery, Part),
    responses(
        (status = 200, body = Page<Notice>),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
    )
)]
pub async fn list_notices(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Query(query): Query<NoticeQuery>,
    part: Part,
) -> Result<Json<Page<Notice>>, ApiError> {
    let user = &caller.user;
    if query.all && !user.is_admin {
        return Err(ApiError::Forbidden(
            "only an administrator may list all notices".to_owned(),
        ));
    }
    let (notices, Part { skip, limit }) = (&shared.notices, part);
    let found = match query.all {
        true => notices.list_announced(skip, limit).await?,
        false => notices.list(&user.id, query.unread, skip, limit).await?,
    };
    Ok(Json(part.hold(found)))
}

/// Announces something to everyone, or to some. For administrators.
#[utoipa::path(
    post,
    path = "/notices",
    tag = "notices",
    request_body = NewAnnouncement,
    responses(
        (status = 201, body = Vec<Notice>),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn announce(
    State(shared): State<Arc<Shared>>,
    Admin(admin): Admin,
    Body(new): Body<NewAnnouncement>,
) -> Result<(StatusCode, Json<Vec<Notice>>), ApiError> {
    check_length("title", &new.title, MAX_TITLE)?;
    check_length("body", &new.body, MAX_BODY)?;
    if new.emails.len() > MAX_EMAILS {
        return Err(ApiError::Invalid(format!(
            "an announcement is for at most {MAX_EMAILS} emails, or for everyone"
        )));
    }
    let starts_at = new.starts_at.unwrap_or_else(Utc::now);
    if new.ends_at.is_some_and(|ends_at| ends_at <= starts_at) {
        return Err(ApiError::Invalid("it ends before it starts".to_owned()));
    }
    let notice = NewNotice {
        starts_at,
        ends_at: new.ends_at,
        ..NewNotice::new(
            notices::NoticeKind::Announcement,
            new.severity.into(),
            &new.title,
            &new.body,
        )
    };
    // All of them first, so that nobody is told if one of the emails is wrong.
    let mut user_ids = BTreeSet::new();
    for email in &new.emails {
        user_ids.insert(shared.users.get_by_email(email).await?.id);
    }
    let mut told = Vec::new();
    for user_id in &user_ids {
        told.push(shared.notices.tell(user_id, &notice).await?);
    }
    if user_ids.is_empty() {
        told.push(shared.notices.announce(&notice).await?);
    }
    for notice in &told {
        shared.note(&admin, "announce", &notice.id).await?;
    }
    let told = told.into_iter().map(Notice::from).collect();
    Ok((StatusCode::CREATED, Json(told)))
}

/// Takes an announcement back. For administrators.
#[utoipa::path(
    delete,
    path = "/notices/{id}",
    tag = "notices",
    params(("id" = String, Path)),
    responses(
        (status = 204, description = "Taken back"),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn delete_announcement(
    State(shared): State<Arc<Shared>>,
    Admin(admin): Admin,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    shared.notices.delete_announcement(&id).await?;
    shared.note(&admin, "delete-announcement", &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Notes that one has read a notice.
#[utoipa::path(
    post,
    path = "/notices/{id}/read",
    tag = "notices",
    params(("id" = String, Path)),
    responses((status = 204, description = "Noted"), (status = 404, body = ErrorBody))
)]
pub async fn note_read(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    shared.notices.note_read(&caller.user.id, Some(&id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Notes that one has read all notices.
#[utoipa::path(
    post,
    path = "/notices/read",
    tag = "notices",
    responses((status = 204, description = "Noted"), (status = 401, body = ErrorBody))
)]
pub async fn note_all_read(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
) -> Result<StatusCode, ApiError> {
    shared.notices.note_read(&caller.user.id, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Says which mail one gets.
#[utoipa::path(
    get,
    path = "/me/mail",
    tag = "users",
    responses((status = 200, body = Mail), (status = 401, body = ErrorBody))
)]
pub async fn get_mail(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
) -> Result<Json<Mail>, ApiError> {
    let refused = shared.notices.get_mail_refusals(&caller.user.id).await?;
    Ok(Json(Mail {
        is_sent: shared.mailer.is_some(),
        refused: refused.into_iter().map(NoticeKind::from).collect(),
    }))
}

/// Chooses which mail one gets.
#[utoipa::path(
    put,
    path = "/me/mail",
    tag = "users",
    request_body = MailChoice,
    responses((status = 200, body = Mail), (status = 401, body = ErrorBody))
)]
pub async fn choose_mail(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Body(choice): Body<MailChoice>,
) -> Result<Json<Mail>, ApiError> {
    let refused: Vec<_> = notices::NoticeKind::ALL
        .into_iter()
        .filter(|kind| *kind != notices::NoticeKind::Account)
        .filter(|kind| choice.refused.contains(&(*kind).into()))
        .collect();
    shared
        .notices
        .set_mail_refusals(&caller.user.id, &refused)
        .await?;
    get_mail(State(shared), caller).await
}

impl From<notices::NoticeKind> for NoticeKind {
    fn from(kind: notices::NoticeKind) -> Self {
        use crate::services::notices::NoticeKind as Known;
        match kind {
            Known::Request => Self::Request,
            Known::Decision => Self::Decision,
            Known::Membership => Self::Membership,
            Known::Time => Self::Time,
            Known::Account => Self::Account,
            Known::Announcement => Self::Announcement,
        }
    }
}

impl From<NoticeKind> for notices::NoticeKind {
    fn from(kind: NoticeKind) -> Self {
        match kind {
            NoticeKind::Request => Self::Request,
            NoticeKind::Decision => Self::Decision,
            NoticeKind::Membership => Self::Membership,
            NoticeKind::Time => Self::Time,
            NoticeKind::Account => Self::Account,
            NoticeKind::Announcement => Self::Announcement,
        }
    }
}

impl From<notices::Severity> for Severity {
    fn from(severity: notices::Severity) -> Self {
        use crate::services::notices::Severity as Known;
        match severity {
            Known::Info => Self::Info,
            Known::Warning => Self::Warning,
            Known::Critical => Self::Critical,
        }
    }
}

impl From<Severity> for notices::Severity {
    fn from(severity: Severity) -> Self {
        match severity {
            Severity::Info => Self::Info,
            Severity::Warning => Self::Warning,
            Severity::Critical => Self::Critical,
        }
    }
}

impl From<notices::Notice> for Notice {
    fn from(notice: notices::Notice) -> Self {
        Self {
            id: notice.id,
            kind: notice.kind.into(),
            severity: notice.severity.into(),
            title: notice.title,
            body: notice.body,
            request_id: notice.request_id,
            is_for_everyone: notice.user_id.is_none(),
            user_id: notice.user_id,
            is_read: notice.is_read,
            starts_at: notice.starts_at,
            ends_at: notice.ends_at,
        }
    }
}
