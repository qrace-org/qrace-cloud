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

//! Who a request is from: the cloud's signature, a registered client's or a job's token, and whether
//! the device takes it

use crate::http::device::Device;
use crate::http::reply::{ApiError, conflict, forbidden, not_found, unauthorized};
use crate::http::request::Request;
use crate::http::server::CLIENTS_LOG;
use crate::services::access::client_signatures::{self, ClientRequest, Refusal};
use crate::services::access::clients::{self, Client, is_client_user};
use crate::services::access::signatures::{self, SignatureError, SignedRequest};
use crate::services::access::{Claims, tokens, users};
use crate::services::devices::switch;
use crate::services::jobs::Job;

/// What a request that nobody is shown to have sent is answered
const UNAUTHENTICATED: &str = "user not authenticated";
/// The header in which the cloud says that its user has leave to calibrate the device
const CALIBRATOR_HEADER: &str = "x-qrace-is-calibrator";
/// how much of what a client's header holds is logged, as anyone may send any
const MAX_LOGGED_LENGTH: usize = 128;

/// Who sent a request
pub(crate) struct Caller {
    pub user_id: String,
    /// whether an admin of the cloud did, which no client is
    pub is_admin: bool,
}

/// What a registered client signed of a request, and who its user is
struct ClientHeaders {
    name: String,
    user: String,
    nonce: String,
    timestamp: String,
    signature: String,
}

/// The registered client's or the cloud's user that signed the request
pub(crate) async fn verify_caller(device: &Device, request: &Request) -> Result<Caller, ApiError> {
    if is_from_client(request) {
        let (_, user_id) = verify_client(device, request).await?;
        return Ok(Caller {
            user_id,
            is_admin: false,
        });
    }
    Ok(Caller {
        user_id: verify_cloud_user(device, request).await?,
        is_admin: is_cloud_admin(request),
    })
}

/// Whether the request says it is from a registered client
pub(crate) fn is_from_client(request: &Request) -> bool {
    request.headers.contains_key("x-client-name")
}

/// The registered client that signed the request to the device, and the id of its user, whose
/// nonce this claims
pub(crate) async fn verify_client(
    device: &Device,
    request: &Request,
) -> Result<(Client, String), ApiError> {
    let headers = read_client_headers(request);
    let signed = headers.get_signed(request);
    let clients_file = device.settings.clients_file.as_deref();
    let max_age = device.settings.cloud_nonce_ttl;
    let outcome =
        client_signatures::verify(&device.db, device.name(), clients_file, max_age, &signed).await;
    log_client_request(&headers, request, outcome.as_ref().err());
    match outcome {
        Ok(client) => {
            let user_id = clients::get_user_id(&client.name, &headers.user);
            Ok((client, user_id))
        }
        Err(_) => Err(unauthorized(UNAUTHENTICATED)),
    }
}

/// Those of the devices that take the registered client that signed the request, whose nonce
/// this claims
pub(crate) async fn list_devices_of_client<'d>(
    devices: impl Iterator<Item = &'d Device>,
    request: &Request,
) -> Result<Vec<&'d Device>, ApiError> {
    let headers = read_client_headers(request);
    let signed = headers.get_signed(request);
    let outcome = match find_devices_taking(devices, &signed) {
        Ok(taking) => claim_nonce_at_first(&taking, &signed)
            .await
            .map(|()| taking),
        Err(refusal) => Err(refusal),
    };
    log_client_request(&headers, request, outcome.as_ref().err());
    outcome.map_err(|_| unauthorized(UNAUTHENTICATED))
}

/// Those of the devices that take the client, or why the last of them does not if none does
fn find_devices_taking<'d>(
    devices: impl Iterator<Item = &'d Device>,
    signed: &ClientRequest<'_>,
) -> Result<Vec<&'d Device>, Refusal> {
    let mut taking = Vec::new();
    let mut refusal = Refusal::NoClients;
    for device in devices {
        let clients_file = device.settings.clients_file.as_deref();
        match client_signatures::identify(clients_file, device.settings.cloud_nonce_ttl, signed) {
            Ok(_) => taking.push(device),
            Err(error) => refusal = error,
        }
    }
    if taking.is_empty() {
        return Err(refusal);
    }
    Ok(taking)
}

/// Claims the request's nonce at the first of the devices, the same one each time
async fn claim_nonce_at_first(
    devices: &[&Device],
    signed: &ClientRequest<'_>,
) -> Result<(), Refusal> {
    let device = devices.first().ok_or(Refusal::NoClients)?;
    let max_age = device.settings.cloud_nonce_ttl;
    client_signatures::claim_nonce(&device.db, device.name(), max_age, signed).await
}

impl ClientHeaders {
    /// What the client signed of the request
    fn get_signed<'r>(&'r self, request: &'r Request) -> ClientRequest<'r> {
        ClientRequest {
            client_name: &self.name,
            user: &self.user,
            nonce: &self.nonce,
            timestamp: &self.timestamp,
            signature: &self.signature,
            method: request.method.as_str(),
            path: &request.path,
            query: &request.query,
            body: &request.body,
            address: request.address,
        }
    }
}

/// The headers that a registered client signs a request with. One that is missing is read as
/// empty, which only the user's may be
fn read_client_headers(request: &Request) -> ClientHeaders {
    let header = |name: &str| request.header(name).unwrap_or_default();
    ClientHeaders {
        name: header("x-client-name"),
        user: header("x-client-user"),
        nonce: header("x-client-request-id"),
        timestamp: header("x-client-timestamp"),
        signature: header("x-client-signature"),
    }
}

/// Logs what a client asked for, and why it was refused if it was, which it is not told
fn log_client_request(headers: &ClientHeaders, request: &Request, refusal: Option<&Refusal>) {
    // written with `{:?}`, which escapes what could pass for another line of the log
    let line = format!(
        "client {:?}, user {:?}, from {}: {} {:?}",
        shorten(&headers.name),
        shorten(&headers.user),
        request
            .address
            .map_or("-".to_owned(), |address| address.to_string()),
        request.method,
        shorten(&request.path)
    );
    match refusal {
        None => tracing::info!(target: CLIENTS_LOG, "{line} accepted"),
        Some(refusal) => tracing::warn!(target: CLIENTS_LOG, "{line} refused: {refusal}"),
    }
}

/// The start of a text, as much as is logged of it
fn shorten(text: &str) -> String {
    text.chars().take(MAX_LOGGED_LENGTH).collect()
}

/// The cloud user that signed the request, whose nonce this claims
pub(crate) async fn verify_cloud_user(
    device: &Device,
    request: &Request,
) -> Result<String, ApiError> {
    let refused = || unauthorized(UNAUTHENTICATED);
    let header = |name: &str| request.header(name).ok_or_else(refused);
    let user_id = header("x-qrace-user-id")?;
    let is_calibrator = request.header(CALIBRATOR_HEADER);
    let signed = SignedRequest {
        user_id: &user_id,
        nonce: &header("x-qrace-request-id")?,
        timestamp: &header("x-qrace-timestamp")?,
        signature: &header("x-qrace-signature")?,
        is_admin: &request.header("x-qrace-is-admin").unwrap_or_default(),
        is_calibrator: is_calibrator.as_deref(),
        method: request.method.as_str(),
        path: request.path.split(['?', '#']).next().unwrap_or_default(),
    };
    let key = &device.cloud.as_ref().ok_or_else(refused)?.public_key;
    let ttl = device.settings.cloud_nonce_ttl;
    match signatures::verify(&device.db, device.name(), key, ttl, &signed).await {
        // a client shows its own key
        Ok(()) if is_client_user(&user_id) => Err(refused()),
        Ok(()) => Ok(user_id),
        Err(SignatureError::Refused) => Err(refused()),
        Err(SignatureError::Db(error)) => Err(error.into()),
    }
}

/// Whether the cloud's header calls the user an admin, which the signature does not have to back
pub(crate) fn is_cloud_admin(request: &Request) -> bool {
    is_true(request.header("x-qrace-is-admin"))
}

/// Whether a header was sent and is true
fn is_true(flag: Option<String>) -> bool {
    flag.is_some_and(|flag| flag.trim().to_lowercase() == "true")
}

/// Refuses a request of a user who may not calibrate the device, as the cloud or the laboratory says
pub(crate) fn check_may_calibrate(device: &Device, request: &Request) -> Result<(), ApiError> {
    check_calibration_allowed(device)?;
    if !is_true(request.header(CALIBRATOR_HEADER)) {
        let message = format!("you have no leave to calibrate {}", device.name());
        return Err(forbidden(message));
    }
    Ok(())
}

/// Refuses whatever lets a user calibrate the device, if its laboratory does not allow that
pub(crate) fn check_calibration_allowed(device: &Device) -> Result<(), ApiError> {
    if !device.settings.is_cloud_calibration_allowed {
        let name = device.name();
        let message = format!("the laboratory of {name} lets no user calibrate it");
        return Err(forbidden(message));
    }
    Ok(())
}

/// The cloud user that signed the request as an admin of the cloud
pub(crate) async fn verify_cloud_admin(
    device: &Device,
    request: &Request,
) -> Result<String, ApiError> {
    let user_id = verify_cloud_user(device, request).await?;
    if !is_cloud_admin(request) {
        return Err(forbidden("Forbidden"));
    }
    Ok(user_id)
}

/// Whether an admin of the cloud sent the request, and the device lets them administer it
pub(crate) fn is_device_admin(device: &Device, request: &Request) -> bool {
    device.settings.is_cloud_admin_allowed && is_cloud_admin(request)
}

/// Refuses a request but of an admin of the cloud, whom the device lets administer it
pub(crate) async fn verify_device_admin(
    device: &Device,
    request: &Request,
) -> Result<(), ApiError> {
    verify_cloud_admin(device, request).await?;
    if !device.settings.is_cloud_admin_allowed {
        let message = format!("the laboratory of {} administers it itself", device.name());
        return Err(forbidden(message));
    }
    Ok(())
}

/// Refuses a request to a device that is switched off
pub(crate) async fn check_online(device: &Device) -> Result<(), ApiError> {
    if switch::is_off(&device.db, device.name()).await? {
        return Err(ApiError::Status(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            format!("{} is offline", device.name()),
        ));
    }
    Ok(())
}

/// The job's token that the request's `authorization` header carries
pub(crate) fn read_bearer_token(request: &Request) -> Result<String, ApiError> {
    request
        .header("authorization")
        .and_then(|header| {
            header
                .split("Bearer ")
                .nth(1)
                .map(|token| token.trim().to_owned())
        })
        .ok_or_else(|| unauthorized(UNAUTHENTICATED))
}

/// What the job's token says, refused if it does not hold
pub(crate) fn decode_token_claims(device: &Device, token: &str) -> Result<Claims, ApiError> {
    tokens::decode(token, device.settings.jwt_secret.expose())
        .map_err(|error| unauthorized(error.to_string()))
}

/// The job of the id, if the user owns it or is an admin of the cloud, who sees those of registered
/// clients only if they may administer the device
pub(crate) async fn get_accessible_job(
    device: &Device,
    job_id: &str,
    user_id: &str,
    is_cloud_admin: bool,
) -> Result<Job, ApiError> {
    // the cloud knows its admins before they have used this device
    if !is_cloud_admin && users::get(&device.db, user_id).await?.is_none() {
        return Err(unauthorized("user not found"));
    }
    let job = device.jobs.get_one(job_id).await?;
    let owner = job.user_id.as_deref();
    let is_of_client = owner.is_some_and(is_client_user);
    let is_visible_to_admins = device.settings.is_cloud_admin_allowed || !is_of_client;
    if owner == Some(user_id) || (is_cloud_admin && is_visible_to_admins) {
        return Ok(job);
    }
    Err(not_found(format!("Job {job_id} not found")))
}

/// The claims of the request's token, which must be of the job, which must exist or not
/// as said
pub(crate) async fn verify_job_claims(
    device: &Device,
    request: &Request,
    job_id: &str,
    should_job_exist: bool,
) -> Result<Claims, ApiError> {
    let claims = decode_token_claims(device, &read_bearer_token(request)?)?;
    if job_id != claims.job_id {
        return Err(forbidden(format!("unexpected job id {job_id}")));
    }
    match get_accessible_job(device, job_id, &claims.user_id, false).await {
        Ok(_) if !should_job_exist => Err(conflict(format!("job {job_id} already exists"))),
        Ok(_) => Ok(claims),
        Err(ApiError::Status(status, _)) if status == axum::http::StatusCode::UNAUTHORIZED => Err(
            unauthorized(format!("job {job_id} does not exist for current user")),
        ),
        Err(ApiError::Status(status, _)) if status == axum::http::StatusCode::NOT_FOUND => {
            if should_job_exist {
                Err(not_found(format!("job {job_id} does not exist")))
            } else {
                Ok(claims)
            }
        }
        Err(error) => Err(error),
    }
}
