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

//! The devices, for the people who use them.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::IntoResponse;
use qrace_cloud_devices::{Answer, Calibration, Device, Request};

use super::Shared;
use super::caller::SignedIn;
use super::page::{Page, Part};
use crate::error::{ApiError, ErrorBody};

/// Lists the devices, by name.
#[utoipa::path(
    get,
    path = "/devices",
    tag = "devices",
    params(Part),
    responses((status = 200, body = Page<Device>), (status = 401, body = ErrorBody))
)]
pub async fn list_devices(
    State(shared): State<Arc<Shared>>,
    _: SignedIn,
    part: Part,
) -> Result<Json<Page<Device>>, ApiError> {
    let devices = shared
        .devices
        .list(|name| shared.links.is_open(name))
        .await?;
    Ok(Json(part.cut(devices)))
}

/// Gets a device.
#[utoipa::path(
    get,
    path = "/devices/{name}",
    tag = "devices",
    params(("name" = String, Path)),
    responses((status = 200, body = Device), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody))
)]
pub async fn get_device(
    State(shared): State<Arc<Shared>>,
    _: SignedIn,
    Path(name): Path<String>,
) -> Result<Json<Device>, ApiError> {
    let device = shared
        .devices
        .get(&name, |name| shared.links.is_open(name))
        .await?;
    Ok(Json(device))
}

/// Gets what the last calibration of a device found.
#[utoipa::path(
    get,
    path = "/calibrations/{name}",
    tag = "devices",
    params(("name" = String, Path, description = "The name of the device")),
    responses(
        (status = 200, body = Calibration),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn get_calibration(
    State(shared): State<Arc<Shared>>,
    _: SignedIn,
    Path(name): Path<String>,
) -> Result<Json<Calibration>, ApiError> {
    Ok(Json(shared.devices.get_calibration(&name).await?))
}

/// Gets the public key of the cloud, which a backend needs to know that a request is from it.
#[utoipa::path(
    get,
    path = "/public-key",
    tag = "devices",
    responses(
        (status = 200, body = String, content_type = "application/x-pem-file"),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn get_public_key(
    State(shared): State<Arc<Shared>>,
) -> Result<impl IntoResponse, ApiError> {
    let key = shared.links.key().ok_or(ApiError::NotFound("such key"))?;
    let kind = [(header::CONTENT_TYPE, "application/x-pem-file")];
    Ok((kind, key.public_pem().to_owned()))
}

impl Shared {
    /// Asks something of a device that this cloud has, for someone.
    pub async fn ask_device(
        &self,
        name: &str,
        asker: &SignedIn,
        request: Request,
    ) -> Result<Answer, ApiError> {
        // Only to see that there is such a device.
        self.devices.get(name, |_| false).await?;
        Ok(self.links.ask(name, &asker.to_asker(), request).await?)
    }
}
