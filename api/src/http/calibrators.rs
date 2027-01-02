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

//! Leave to calibrate a device, which administrators give to users and take back.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::Shared;
use super::caller::Admin;
use crate::error::{ApiError, ErrorBody};

/// Lets a user book a device for calibration. An administrator approves each booking. They are told. For administrators.
#[utoipa::path(
    put,
    path = "/users/{id}/calibration/{device}",
    tag = "users",
    params(("id" = String, Path), ("device" = String, Path)),
    responses(
        (status = 204, description = "Done"),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn grant_calibration(
    State(shared): State<Arc<Shared>>,
    Admin(admin): Admin,
    Path((id, device)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    if shared.calibrators.grant(&id, &device).await? {
        let subject = format!("{id} {device}");
        shared.note(&admin, "grant-calibration", &subject).await?;
        Shared::log_untold(shared.tell_of_leave(&id, &device, true).await);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Lets a user book a device for calibration no more, and cancels their bookings for that, also one that is under way, as soon as the device is
/// online. They are told. For administrators.
#[utoipa::path(
    delete,
    path = "/users/{id}/calibration/{device}",
    tag = "users",
    params(("id" = String, Path), ("device" = String, Path)),
    responses(
        (status = 204, description = "Done"),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn take_back_calibration(
    State(shared): State<Arc<Shared>>,
    Admin(admin): Admin,
    Path((id, device)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let ended = shared.calibrators.take_back(&id, &device).await?;
    let subject = format!("{id} {device}");
    shared
        .note(&admin, "take-back-calibration", &subject)
        .await?;
    for request_id in ended {
        shared.notices.delete_of_request(&request_id).await?;
    }
    Shared::log_untold(shared.tell_of_leave(&id, &device, false).await);
    shared.forget_soon();
    Ok(StatusCode::NO_CONTENT)
}
