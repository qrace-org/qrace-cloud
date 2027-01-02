// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The users and their job tokens

use chrono::Utc;
use rand::Rng;
use serde::Serialize;

use crate::http::device::Device;
use crate::http::middleware::auth::{verify_cloud_admin, verify_cloud_user, verify_device_admin};
use crate::http::reply::{ApiError, Reply, forbidden, model, success};
use crate::http::request::Request;
use crate::http::request::body::{self, Fields};
use crate::http::router::{Route, routes};
use crate::libs::validation::json::Json;
use crate::libs::validation::values::{Coerced, to_bool, to_str};
use crate::services::access::clients::is_client_user;
use crate::services::access::{Claims, User, tokens, users};
use crate::services::{bookings, jobs};

pub(super) const ROUTES: &[Route] = routes![
    POST "/token" => create_token(device, request),
    DELETE "/users/{user_id}" => remove_user(device, request, user_id),
    DELETE "/users/{user_id}/calibration" => end_calibration(device, request, user_id),
];

/// A job's token, encrypted for the cloud
#[derive(Serialize)]
struct Token {
    access_token: String,
    token_type: &'static str,
}

/// A token for a job of the user's
async fn create_token(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    let body = body::read(request)?;
    let cloud_user_id = verify_cloud_user(device, request).await?;
    let claims = read_claims(body)?;
    if claims.user_id != cloud_user_id {
        return Err(forbidden("Forbidden"));
    }
    let user = get_or_create_user(device, &claims.user_id).await?;
    let claims = Claims {
        user_id: user.id,
        ..claims
    };
    model(&Token {
        access_token: encrypt_token(device, &claims)?,
        token_type: "bearer",
    })
}

/// Erases a user, as an admin asks. One of a client with a key is the laboratory's
async fn remove_user(device: &Device, request: &Request, user_id: &str) -> Result<Reply, ApiError> {
    if is_client_user(user_id) {
        verify_device_admin(device, request).await?;
    } else {
        verify_cloud_admin(device, request).await?;
    }
    erase(device, user_id).await?;
    success("User deleted".to_owned())
}

/// Deletes the user's bookings for calibration that have not ended, as the cloud has taken back their
/// leave
async fn end_calibration(
    device: &Device,
    request: &Request,
    user_id: &str,
) -> Result<Reply, ApiError> {
    verify_cloud_admin(device, request).await?;
    bookings::delete_calibrations_of(&device.db, device.name(), user_id, Utc::now()).await?;
    device.wake_heavy_worker();
    success("Bookings deleted".to_owned())
}

/// The user of the id, made up with a random email domain if there is none
pub(super) async fn get_or_create_user(device: &Device, user_id: &str) -> Result<User, ApiError> {
    let domain: String = {
        let mut random = rand::thread_rng();
        (0..10)
            .map(|_| char::from(random.gen_range(b'a'..=b'z')))
            .collect()
    };
    Ok(users::get_or_create(&device.db, user_id, &domain).await?)
}

/// Erases the user: cancels their jobs that have not ended, removes them from their jobs,
/// and deletes them and their bookings that have not ended
async fn erase(device: &Device, user_id: &str) -> Result<(), ApiError> {
    jobs::actions::forget_user(&device.jobs, user_id).await?;
    users::delete(&device.db, user_id, Utc::now()).await?;
    device.wake_heavy_worker();
    Ok(())
}

/// What the body asks a token to say
fn read_claims(body: Option<Json>) -> Result<Claims, ApiError> {
    let mut fields = Fields::of(body)?;
    let job_id = fields.text("job_id");
    let user_id = fields.text("user_id");
    let is_pulse_allowed = fields.given("is_pulse_allowed", to_bool);
    let project_id = fields.given("project_id", to_opt_str);
    let (Some(job_id), Some(user_id)) = (job_id, user_id) else {
        return Err(ApiError::Validation(fields.errors));
    };
    fields.finish()?;
    Ok(Claims {
        job_id,
        user_id,
        is_pulse_allowed: is_pulse_allowed.unwrap_or_default(),
        project_id: project_id.flatten(),
    })
}

/// A string, or null for none
fn to_opt_str(value: &Json) -> Coerced<Option<String>> {
    match value {
        Json::Null => Ok(None),
        _ => to_str(value).map(Some),
    }
}

/// A token of the claims that only the cloud can read
fn encrypt_token(device: &Device, claims: &Claims) -> Result<String, ApiError> {
    let token = tokens::encode(
        claims,
        device.settings.jwt_secret.expose(),
        device.settings.jwt_ttl,
    );
    let cloud = device
        .cloud
        .as_ref()
        .ok_or_else(|| ApiError::Unexpected("there is no cloud to encrypt it for".to_owned()))?;
    cloud
        .public_key
        .encrypt(token.as_bytes())
        .map_err(|error| ApiError::Unexpected(error.to_string()))
}
