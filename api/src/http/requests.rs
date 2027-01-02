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

//! What users ask for, and what those who decide say.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::body::{Body, check_length, check_max_length};
use super::caller::Caller;
use super::page::{Page, Part};
use super::projects::{check_storage, check_texts, check_time};
use super::{Shared, finish};
use crate::error::{ApiError, ErrorBody};
use crate::services::accounts;

/// The most characters with which one says why.
pub(super) const MAX_REASON: usize = 2000;

/// What a user asks for.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Wish {
    /// A project of which they are the owner. Administrators decide on it.
    NewProject {
        name: String,
        #[serde(default)]
        description: String,
        qpu_seconds: f64,
        /// Whether it is encrypted from its start.
        #[serde(default)]
        is_encrypted: bool,
    },
    /// More time for a project of theirs. Administrators decide on it.
    Time {
        project_id: String,
        qpu_seconds: f64,
    },
    /// More storage for the files of a project of theirs. Administrators decide on it.
    Storage { project_id: String, bytes: i64 },
    /// Leave for the jobs of a project of theirs to have pulses of their own. Administrators decide on it.
    Pulses { project_id: String },
    /// To be a member of a project, whose id someone in it gave them. Its owner decides on it.
    Membership { project_id: String },
    /// Leave to calibrate a device. Administrators decide on it.
    Calibration { device: String },
    /// The approval of a booking for calibration. Administrators decide on it. The cloud asks for it when one makes or moves such a
    /// booking, and nobody else can.
    Booking {
        device: String,
        booking_id: String,
        /// The project that it is for, if it is for one.
        #[serde(skip_serializing_if = "Option::is_none")]
        project_id: Option<String>,
        starts_at: DateTime<Utc>,
        ends_at: DateTime<Utc>,
    },
}

/// Where a request is.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum RequestStatus {
    Pending,
    Granted,
    Declined,
    /// The one who asked took it back.
    Withdrawn,
}

/// What a user asked for, and what became of it.
#[derive(Debug, Serialize, ToSchema)]
pub struct Request {
    id: String,
    user_id: String,
    /// The email of the user.
    email: String,
    wish: Wish,
    /// The name of the real device, if it is about the digital twin of one.
    #[serde(skip_serializing_if = "Option::is_none")]
    twin_of: Option<String>,
    /// The name of the project it is about. Empty if it is about none.
    project_name: String,
    reason: String,
    status: RequestStatus,
    /// What the one who decided had to say.
    answer: Option<String>,
    created_at: DateTime<Utc>,
    decided_at: Option<DateTime<Utc>>,
    /// The email of the one who decided. The one who asked is not told it, unless they are an administrator.
    decided_by: Option<String>,
    /// The time that it was granted with, if it asked for time.
    granted_qpu_seconds: Option<f64>,
}

/// A request to be.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewRequest {
    wish: Wish,
    /// Why, for the one who decides.
    reason: String,
}

/// What is decided on a request.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    is_granted: bool,
    /// The time to give, if it is another than was asked for.
    qpu_seconds: Option<f64>,
    /// What to tell the one who asked.
    #[serde(default)]
    answer: String,
}

/// Which requests to list.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RequestQuery {
    /// Those that one decides on, and not those that one made.
    #[serde(default)]
    to_decide: bool,
    /// All without it.
    #[param(inline)]
    status: Option<RequestStatus>,
}

/// Lists the requests that one made, or that one decides on, the newest first.
#[utoipa::path(
    get,
    path = "/requests",
    tag = "requests",
    params(RequestQuery, Part),
    responses((status = 200, body = Page<Request>), (status = 401, body = ErrorBody))
)]
pub async fn list_requests(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Query(query): Query<RequestQuery>,
    part: Part,
) -> Result<Json<Page<Request>>, ApiError> {
    let filter = accounts::RequestFilter {
        is_to_decide: query.to_decide,
        status: query.status.map(Into::into),
    };
    let found = shared
        .requests
        .list(&caller.user, filter, part.skip, part.limit)
        .await?;
    let requests: Vec<Request> = found
        .into_iter()
        .map(|request| show_request(request, &caller.user))
        .collect();
    Ok(Json(part.hold(requests)))
}

/// Asks for a project, for time, storage or pulses, to be in a project, or to calibrate a device. Those who decide are told.
#[utoipa::path(
    post,
    path = "/requests",
    tag = "requests",
    request_body = NewRequest,
    responses(
        (status = 201, body = Request),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn create_request(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Body(new): Body<NewRequest>,
) -> Result<(StatusCode, Json<Request>), ApiError> {
    check_length("reason", &new.reason, MAX_REASON)?;
    match &new.wish {
        Wish::NewProject {
            name,
            description,
            qpu_seconds,
            ..
        } => {
            check_texts(Some(name), Some(description))?;
            check_time(*qpu_seconds)?;
        }
        Wish::Time { qpu_seconds, .. } => {
            check_time(*qpu_seconds)?;
            if *qpu_seconds == 0.0 {
                return Err(ApiError::Invalid("ask for more than 0 seconds".to_owned()));
            }
        }
        Wish::Storage { bytes, .. } => {
            check_storage(*bytes)?;
            if *bytes == 0 {
                return Err(ApiError::Invalid("ask for more than 0 bytes".to_owned()));
            }
        }
        // The services refuse one for a booking.
        Wish::Pulses { .. }
        | Wish::Membership { .. }
        | Wish::Calibration { .. }
        | Wish::Booking { .. } => {}
    }
    // Let us therefore draw near with boldness to the throne of grace, that we may receive mercy, and may find grace for
    // help in time of need. (Hebrews 4:16)
    let request = shared
        .requests
        .create(&caller.user, &new.wish.into(), new.reason.trim())
        .await?;
    Shared::log_untold(shared.tell_of_request(&request).await);
    Ok((
        StatusCode::CREATED,
        Json(show_request(request, &caller.user)),
    ))
}

/// Gets a request that one made, or that one decides on.
#[utoipa::path(
    get,
    path = "/requests/{id}",
    tag = "requests",
    params(("id" = String, Path)),
    responses((status = 200, body = Request), (status = 404, body = ErrorBody))
)]
pub async fn get_request(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<Json<Request>, ApiError> {
    let request = shared.requests.get_for(&caller.user, &id).await?;
    Ok(Json(show_request(request, &caller.user)))
}

/// Takes back a request that one made. One for the approval of a booking cancels that.
#[utoipa::path(
    delete,
    path = "/requests/{id}",
    tag = "requests",
    params(("id" = String, Path)),
    responses(
        (status = 204, description = "Taken back"),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn withdraw_request(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    finish(async move {
        shared.withdraw_booking(&caller, &id).await?;
        shared.requests.withdraw(&caller.user, &id).await?;
        shared.notices.delete_of_request(&id).await?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// Grants a request, which gives what it asks for or another time, or declines it. The one who asked is told.
///
/// One for the approval of a booking needs the device to be online. If it is declined, the booking is cancelled.
#[utoipa::path(
    post,
    path = "/requests/{id}/decision",
    tag = "requests",
    params(("id" = String, Path)),
    request_body = Decision,
    responses(
        (status = 200, body = Request),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn decide_request(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(id): Path<String>,
    Body(decision): Body<Decision>,
) -> Result<Json<Request>, ApiError> {
    check_max_length("answer", &decision.answer, MAX_REASON)?;
    decision.qpu_seconds.map(check_time).transpose()?;
    finish(async move {
        let is_granted = decision.is_granted;
        let decision = accounts::Decision {
            is_granted,
            qpu_seconds: decision.qpu_seconds,
            answer: decision.answer.trim(),
        };
        shared.decide_booking(&caller.user, &id, decision).await?;
        // But to each one of us was the grace given according to the measure of the gift of Christ. (Ephesians 4:7)
        let request = shared.requests.decide(&caller.user, &id, decision).await?;
        let action = if is_granted {
            "grant-request"
        } else {
            "decline-request"
        };
        shared.note(&caller.user, action, &id).await?;
        if let Some(project_id) = request.project_id.as_deref().filter(|_| is_granted) {
            Shared::log_untold(shared.tell_members(project_id).await);
        }
        Shared::log_untold(shared.tell_of_decision(&request).await);
        Ok(Json(show_request(request, &caller.user)))
    })
    .await
}

impl From<Wish> for accounts::Wish {
    fn from(wish: Wish) -> Self {
        match wish {
            Wish::NewProject {
                name,
                description,
                qpu_seconds,
                is_encrypted,
            } => Self::NewProject {
                name: name.trim().to_owned(),
                description,
                qpu_seconds,
                is_encrypted,
            },
            Wish::Time {
                project_id,
                qpu_seconds,
            } => Self::Time {
                project_id,
                qpu_seconds,
            },
            Wish::Storage { project_id, bytes } => Self::Storage { project_id, bytes },
            Wish::Pulses { project_id } => Self::Pulses { project_id },
            Wish::Membership { project_id } => Self::Membership { project_id },
            Wish::Calibration { device } => Self::Calibration { device },
            Wish::Booking {
                device,
                booking_id,
                project_id,
                starts_at,
                ends_at,
            } => Self::Booking(accounts::BookingWish {
                device,
                booking_id,
                project_id,
                starts_at,
                ends_at,
            }),
        }
    }
}

impl From<accounts::Wish> for Wish {
    fn from(wish: accounts::Wish) -> Self {
        use crate::services::accounts::Wish as Known;
        match wish {
            Known::NewProject {
                name,
                description,
                qpu_seconds,
                is_encrypted,
            } => Self::NewProject {
                name,
                description,
                qpu_seconds,
                is_encrypted,
            },
            Known::Time {
                project_id,
                qpu_seconds,
            } => Self::Time {
                project_id,
                qpu_seconds,
            },
            Known::Storage { project_id, bytes } => Self::Storage { project_id, bytes },
            Known::Pulses { project_id } => Self::Pulses { project_id },
            Known::Membership { project_id } => Self::Membership { project_id },
            Known::Calibration { device } => Self::Calibration { device },
            Known::Booking(booking) => Self::Booking {
                device: booking.device,
                booking_id: booking.booking_id,
                project_id: booking.project_id,
                starts_at: booking.starts_at,
                ends_at: booking.ends_at,
            },
        }
    }
}

impl From<RequestStatus> for accounts::RequestStatus {
    fn from(status: RequestStatus) -> Self {
        match status {
            RequestStatus::Pending => Self::Pending,
            RequestStatus::Granted => Self::Granted,
            RequestStatus::Declined => Self::Declined,
            RequestStatus::Withdrawn => Self::Withdrawn,
        }
    }
}

impl From<accounts::RequestStatus> for RequestStatus {
    fn from(status: accounts::RequestStatus) -> Self {
        use crate::services::accounts::RequestStatus as Known;
        match status {
            Known::Pending => Self::Pending,
            Known::Granted => Self::Granted,
            Known::Declined => Self::Declined,
            Known::Withdrawn => Self::Withdrawn,
        }
    }
}

impl From<accounts::Request> for Request {
    fn from(request: accounts::Request) -> Self {
        Self {
            id: request.id,
            user_id: request.user_id,
            email: request.email,
            wish: request.wish.into(),
            twin_of: request.twin_of,
            project_name: request.project_name,
            reason: request.reason,
            status: request.status.into(),
            answer: request.answer.filter(|answer| !answer.is_empty()),
            created_at: request.created_at,
            decided_at: request.decided_at,
            // Only `show_request` says it.
            decided_by: None,
            granted_qpu_seconds: request.granted_qpu_seconds,
        }
    }
}

/// A request as a user sees it. Who asks for a place in a project may not know its owner, so they are not told who declined.
fn show_request(request: accounts::Request, user: &accounts::User) -> Request {
    let is_told = user.is_admin || request.user_id != user.id;
    let decided_by = request.decided_by.clone().filter(|_| is_told);
    Request {
        decided_by,
        ..request.into()
    }
}
