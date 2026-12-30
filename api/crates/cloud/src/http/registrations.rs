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

//! How devices come and go: an administrator adds one and gets a token, with which its runner registers.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use qrace_cloud_devices::{Registration, RegistrationToken};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::Shared;
use super::body::Body;
use super::caller::Admin;
use crate::error::{ApiError, ErrorBody};

/// A device to be.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewDevice {
    /// Up to 64 of a-z, A-Z, 0-9, `-` and `_`.
    name: String,
}

/// What a computer needs to become the runner of a device, within 30 minutes and once. The token is shown this once.
#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedRegistration {
    /// The name of the device.
    device: String,
    token: String,
    expires_at: DateTime<Utc>,
    /// The SHA-256 of the cloud's public key, with which a runner checks that it speaks to this cloud.
    fingerprint: String,
}

/// The device whose runner a computer is now.
#[derive(Debug, Serialize, ToSchema)]
pub struct Registered {
    /// The name of the device.
    device: String,
}

/// Prepares a device, for administrators. It is there once its runner has registered with the token.
#[utoipa::path(
    post,
    path = "/devices",
    tag = "devices",
    request_body = NewDevice,
    responses(
        (status = 201, body = CreatedRegistration),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn add_device(
    State(shared): State<Arc<Shared>>,
    Admin(user): Admin,
    Body(new): Body<NewDevice>,
) -> Result<(StatusCode, Json<CreatedRegistration>), ApiError> {
    let token = shared.devices.offer_new(&new.name, Some(&user.id)).await?;
    shared.note(&user, "add-device", &token.device).await?;
    Ok((StatusCode::CREATED, Json(shared.describe_token(token))))
}

/// Makes a token for another computer to become the runner of a device, for administrators. The one before it goes on until the
/// token is used.
#[utoipa::path(
    post,
    path = "/devices/{name}/token",
    tag = "devices",
    params(("name" = String, Path)),
    responses(
        (status = 201, body = CreatedRegistration),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn renew_token(
    State(shared): State<Arc<Shared>>,
    Admin(user): Admin,
    Path(name): Path<String>,
) -> Result<(StatusCode, Json<CreatedRegistration>), ApiError> {
    let token = shared.devices.offer_again(&name, &user.id).await?;
    shared
        .note(&user, "create-device-token", &token.device)
        .await?;
    Ok((StatusCode::CREATED, Json(shared.describe_token(token))))
}

/// Deletes a device, for administrators. Its runner gets in no more, its jobs that have not ended fail, and the others stay.
#[utoipa::path(
    delete,
    path = "/devices/{name}",
    tag = "devices",
    params(("name" = String, Path)),
    responses(
        (status = 204),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn delete_device(
    State(shared): State<Arc<Shared>>,
    Admin(user): Admin,
    Path(name): Path<String>,
) -> Result<StatusCode, ApiError> {
    shared.devices.delete(&name).await?;
    // What fails from here on is done within an hour, as the cloud cleans up.
    shared.leave_deleted_devices().await?;
    shared.note(&user, "delete-device", &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Makes the computer that asks the runner of a device. It needs no login, as it shows the token that an administrator made.
#[utoipa::path(
    post,
    path = "/registrations",
    tag = "devices",
    request_body = Registration,
    responses(
        (status = 200, body = Registered),
        (status = 403, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn register_runner(
    State(shared): State<Arc<Shared>>,
    Body(registration): Body<Registration>,
) -> Result<Json<Registered>, ApiError> {
    let fingerprint = shared.links.key().fingerprint();
    let device = shared.devices.register(&registration, &fingerprint).await?;
    shared.note_of("runner", "register-device", &device).await?;
    tracing::info!("{device} has a new runner");
    Ok(Json(Registered { device }))
}

impl Shared {
    /// A token as the one who asked for it sees it.
    fn describe_token(&self, token: RegistrationToken) -> CreatedRegistration {
        CreatedRegistration {
            device: token.device,
            token: token.secret,
            expires_at: token.expires_at,
            fingerprint: self.links.key().fingerprint(),
        }
    }
}
