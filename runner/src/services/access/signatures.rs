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

//! The cloud's signature of a request, which says which of its users sent it
//!
//! The signature covers the headers, the method and the path, so that the headers cannot be
//! given admin or moved to another route.

use std::time::Duration;

use chrono::Utc;

use crate::libs::cloud::PublicKey;
use crate::libs::db::{Db, DbError};
use crate::services::access::nonces;

/// What the cloud signs of a request: its headers, its method and its path
// it only borrows the request's headers while the signature is checked, hence `'r`
pub struct SignedRequest<'r> {
    pub user_id: &'r str,
    pub nonce: &'r str,
    pub timestamp: &'r str,
    pub signature: &'r str,
    /// the header that says whether the user is an admin, as sent
    pub is_admin: &'r str,
    /// the header that says that the user has leave to calibrate the device, if it was sent
    pub is_calibrator: Option<&'r str>,
    pub method: &'r str,
    pub path: &'r str,
}

/// Why a request's signature was not taken
#[derive(Debug, thiserror::Error)]
pub enum SignatureError {
    #[error("the request's signature is refused")]
    Refused,
    #[error(transparent)]
    Db(#[from] DbError),
}

/// Checks the cloud's signature, the request's age and its nonce, which this claims before the
/// route runs, so that the request cannot be replayed while in flight
pub async fn verify(
    db: &Db,
    device_name: &str,
    key: &PublicKey,
    nonce_ttl: f64,
    request: &SignedRequest<'_>,
) -> Result<(), SignatureError> {
    check_signature(key, request)?;
    check_age(request.timestamp, nonce_ttl)?;
    claim_nonce(db, device_name, request.nonce, nonce_ttl).await
}

/// Refuses a signature that the cloud's key did not make of the request
fn check_signature(key: &PublicKey, request: &SignedRequest<'_>) -> Result<(), SignatureError> {
    let mut message = format!(
        "{}|{}|{}|{}|{}|{}",
        request.user_id,
        request.nonce,
        request.timestamp,
        request.is_admin,
        request.method,
        request.path
    );
    // a runner that does not know the header refuses such a request
    if let Some(is_calibrator) = request.is_calibrator {
        message += &format!("|{is_calibrator}");
    }
    if !key.verify(message.as_bytes(), request.signature) {
        return Err(SignatureError::Refused);
    }
    Ok(())
}

/// Refuses a request signed longer ago than a nonce is kept, or in the future
fn check_age(timestamp: &str, nonce_ttl: f64) -> Result<(), SignatureError> {
    let now = Utc::now().timestamp_micros() as f64 / 1e6;
    let age = now - parse_seconds(timestamp).ok_or(SignatureError::Refused)?;
    if age > nonce_ttl || age < 0.0 {
        tracing::error!("the nonce of timestamp {timestamp} is {age}s old");
        return Err(SignatureError::Refused);
    }
    Ok(())
}

/// Refuses a nonce that another request has used
async fn claim_nonce(
    db: &Db,
    device_name: &str,
    nonce: &str,
    nonce_ttl: f64,
) -> Result<(), SignatureError> {
    let kept = Duration::try_from_secs_f64(nonce_ttl).unwrap_or_default();
    if !nonces::claim(db, device_name, nonce, kept).await? {
        tracing::error!("duplicate request nonce: '{nonce}'");
        return Err(SignatureError::Refused);
    }
    Ok(())
}

/// Seconds as Python's `float` reads them
fn parse_seconds(text: &str) -> Option<f64> {
    text.trim().replace('_', "").parse().ok()
}
