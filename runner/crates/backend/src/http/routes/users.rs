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

//! The users, their profiles and their job tokens

use chrono::Utc;
use qrace_backend_access::{Claims, User, tokens, users};
use qrace_backend_validation::json::Json;
use qrace_backend_validation::values::{to_bool, to_int};
use rand::Rng;
use serde::Serialize;

use crate::http::device::Device;
use crate::http::middleware::auth::{check_online, verify_mss_admin, verify_mss_user};
use crate::http::reply::{ApiError, Reply, conflict, forbidden, model, not_found, success};
use crate::http::request::Request;
use crate::http::request::body::{self, Fields, Query};
use crate::http::router::{Route, routes};

pub(super) const ROUTES: &[Route] = routes![
    GET "/me" => view_profile(device, request),
    DELETE "/me" => delete_profile(device, request),
    POST "/token" => create_token(device, request),
    POST "/users" => create_user(device, request),
    DELETE "/users/{user_id}" => remove_user(device, request, user_id),
    GET "/users" => view_users(device, request),
];

/// A page of the records asked for
#[derive(Serialize)]
pub(super) struct Page<T> {
    pub skip: i64,
    pub limit: Option<i64>,
    pub data: Vec<T>,
}

/// A job's token, encrypted for MSS
#[derive(Serialize)]
struct Token {
    access_token: String,
    token_type: &'static str,
}

/// The user's own record
async fn view_profile(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    let user_id = verify_mss_user(device, request).await?;
    let user = users::get(&device.db, &user_id).await?;
    model(&user.ok_or_else(|| not_found("user not found"))?)
}

/// Erases the user who asks
async fn delete_profile(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    check_online(device).await?;
    let user_id = verify_mss_user(device, request).await?;
    erase(device, &user_id).await?;
    success("Profile deleted".to_owned())
}

/// A token for a job of the user's
async fn create_token(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    let body = body::read(request)?;
    let mss_user_id = verify_mss_user(device, request).await?;
    let claims = read_claims(body)?;
    if claims.user_id != mss_user_id {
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

/// Creates a user for an admin, refusing an id or an email that is taken
async fn create_user(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    let body = body::read(request)?;
    verify_mss_admin(device, request).await?;
    let user = read_new_user(body)?;
    if !users::create(&device.db, &user).await? {
        return Err(conflict(format!(
            "a user with the id {} or the email {} already exists",
            user.id, user.email
        )));
    }
    model(&user)
}

/// Erases a user, as an admin asks
async fn remove_user(device: &Device, request: &Request, user_id: &str) -> Result<Reply, ApiError> {
    verify_mss_admin(device, request).await?;
    erase(device, user_id).await?;
    success("User deleted".to_owned())
}

/// A page of the users, for an admin
async fn view_users(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_mss_admin(device, request).await?;
    let mut query = Query::of(request);
    let skip = query.read("skip", to_int).unwrap_or(0);
    let limit = query.read("limit", to_int);
    query.finish()?;
    let data = users::list(&device.db, skip, limit).await?;
    model(&Page { skip, limit, data })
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
    qrace_backend_jobs::actions::forget_user(&device.jobs, user_id).await?;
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
    let (Some(job_id), Some(user_id)) = (job_id, user_id) else {
        return Err(ApiError::Validation(fields.errors));
    };
    fields.finish()?;
    Ok(Claims {
        job_id,
        user_id,
        is_pulse_allowed: is_pulse_allowed.unwrap_or_default(),
    })
}

/// A token of the claims that only MSS can read
fn encrypt_token(device: &Device, claims: &Claims) -> Result<String, ApiError> {
    let token = tokens::encode(
        claims,
        device.settings.jwt_secret.expose(),
        device.settings.jwt_ttl,
    );
    device
        .mss_public_key
        .encrypt(token.as_bytes())
        .map_err(|error| ApiError::Unexpected(error.to_string()))
}

/// The user the body describes, who is no admin unless it says so
fn read_new_user(body: Option<Json>) -> Result<User, ApiError> {
    let mut fields = Fields::of(body)?;
    let id = fields.text("id");
    let name = fields.text("name");
    let email = fields.text("email");
    let is_admin = fields.given("is_admin", to_bool);
    let (Some(id), Some(name), Some(email)) = (id, name, email) else {
        return Err(ApiError::Validation(fields.errors));
    };
    fields.finish()?;
    Ok(User {
        id,
        name,
        email,
        is_admin: is_admin.unwrap_or_default(),
    })
}
