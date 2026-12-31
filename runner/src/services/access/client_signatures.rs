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

//! A registered client's signature of a request
//!
//! It covers all that the request asks for, its body and the device's name included, so that
//! a request someone copies can neither be changed nor be sent to another device, and its
//! nonce, so that it cannot be sent again.

use std::net::IpAddr;
use std::path::Path;
use std::time::Duration;

use chrono::Utc;
use sha2::{Digest, Sha256};

use crate::libs::db::{Db, DbError};
use crate::services::access::clients::{self, Client, ClientsError};
use crate::services::access::nonces;

/// The first line of what is signed, so that no signature made for something else fits
const SCHEME: &str = "qrace-client-v1";
/// how far ahead of this machine's clock, in seconds, a client's may be
const MAX_CLOCK_LEAD: f64 = 30.0;
/// for how long, in seconds, a request may be taken at most, whatever the device's settings say
const LONGEST_AGE: f64 = 300.0;
const MAX_TEXT_LENGTH: usize = 128;

/// What a client signs of a request, and where the request came from
// it only borrows the request while it is checked, hence `'r`
pub struct ClientRequest<'r> {
    pub client_name: &'r str,
    /// whom of its users the client sends the request for; empty for itself
    pub user: &'r str,
    pub nonce: &'r str,
    /// the seconds since 1970
    pub timestamp: &'r str,
    pub signature: &'r str,
    pub method: &'r str,
    pub path: &'r str,
    pub query: &'r str,
    pub body: &'r [u8],
    pub address: Option<IpAddr>,
}

/// Why a client's request was not taken, for the log and not for whoever sent it
#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    #[error("the device takes no clients")]
    NoClients,
    #[error("no such client")]
    UnknownClient,
    #[error("the client may not send requests from this address")]
    Address,
    #[error("the client's registration has expired")]
    Expired,
    #[error("the signature is not the client's")]
    Signature,
    #[error("the path does not start with the device's name")]
    Device,
    #[error("the user or the request id is not made of letters, digits, '-', '_', '.' or '@'")]
    Text,
    #[error("the request is too old, or from the future")]
    Age,
    #[error("the request was sent before")]
    Replayed,
    #[error(transparent)]
    Clients(#[from] ClientsError),
    #[error(transparent)]
    Db(#[from] DbError),
}

/// The client that signed the request to the device, whose nonce this claims
pub async fn verify(
    db: &Db,
    device_name: &str,
    clients_file: Option<&Path>,
    max_age: f64,
    request: &ClientRequest<'_>,
) -> Result<Client, Refusal> {
    let client = identify(clients_file, max_age, request)?;
    check_device(device_name, request.path)?;
    claim_nonce(db, device_name, max_age, request).await?;
    Ok(client)
}

/// The client that signed the request, which may have been sent before
pub fn identify(
    clients_file: Option<&Path>,
    max_age: f64,
    request: &ClientRequest<'_>,
) -> Result<Client, Refusal> {
    let clients_file = clients_file.ok_or(Refusal::NoClients)?;
    let client =
        clients::read_one(clients_file, request.client_name)?.ok_or(Refusal::UnknownClient)?;
    check_address(&client, request.address)?;
    if client.is_expired() {
        return Err(Refusal::Expired);
    }
    check_signature(&client, request)?;
    check_texts(request)?;
    check_age(request.timestamp, max_age)?;
    Ok(client)
}

/// Refuses a request whose nonce the client has used
pub async fn claim_nonce(
    db: &Db,
    device_name: &str,
    max_age: f64,
    request: &ClientRequest<'_>,
) -> Result<(), Refusal> {
    // a request from the future stays young for longer
    let kept = max_age.min(LONGEST_AGE) + MAX_CLOCK_LEAD;
    let kept = Duration::try_from_secs_f64(kept).unwrap_or_default();
    // under the client's name, so that no client can use up another's nonces, or the cloud's
    let nonce = format!("client:{}:{}", request.client_name, request.nonce);
    if !nonces::claim(db, device_name, &nonce, kept).await? {
        return Err(Refusal::Replayed);
    }
    Ok(())
}

/// What a client signs: a line for each thing the request says
pub fn get_signed_message(request: &ClientRequest<'_>) -> String {
    let body_digest = format!("{:x}", Sha256::digest(request.body));
    [
        SCHEME,
        request.client_name,
        request.user,
        request.nonce,
        request.timestamp,
        request.method,
        request.path,
        request.query,
        &body_digest,
    ]
    .join("\n")
}

/// Refuses a request from an address that is not of the client's networks, or not known
fn check_address(client: &Client, address: Option<IpAddr>) -> Result<(), Refusal> {
    match address {
        Some(address) if client.is_allowed_from(address) => Ok(()),
        _ => Err(Refusal::Address),
    }
}

/// Refuses a signature that the client's key did not make of the request
fn check_signature(client: &Client, request: &ClientRequest<'_>) -> Result<(), Refusal> {
    let message = get_signed_message(request);
    if !client
        .public_key
        .verify_short_salt(message.as_bytes(), request.signature)
    {
        return Err(Refusal::Signature);
    }
    Ok(())
}

/// Refuses a user or a nonce that is not safe to keep and to log
fn check_texts(request: &ClientRequest<'_>) -> Result<(), Refusal> {
    let is_safe = |text: &str| {
        text.len() <= MAX_TEXT_LENGTH
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.@".contains(c))
    };
    if request.nonce.is_empty() || !is_safe(request.nonce) || !is_safe(request.user) {
        return Err(Refusal::Text);
    }
    Ok(())
}

/// Refuses a request signed longer ago than its nonce is kept, or too far in the future
fn check_age(timestamp: &str, max_age: f64) -> Result<(), Refusal> {
    let signed_at: f64 = timestamp.parse().map_err(|_| Refusal::Age)?;
    let now = Utc::now().timestamp_micros() as f64 / 1e6;
    let age = now - signed_at;
    // written so that it refuses an age that is not a number too
    let is_fresh = age >= -MAX_CLOCK_LEAD && age <= max_age.min(LONGEST_AGE);
    if !is_fresh {
        return Err(Refusal::Age);
    }
    Ok(())
}

/// Refuses a path that does not name the device, as its signature would hold on others
fn check_device(device_name: &str, path: &str) -> Result<(), Refusal> {
    if !path.starts_with(&format!("/{device_name}/")) {
        return Err(Refusal::Device);
    }
    Ok(())
}
