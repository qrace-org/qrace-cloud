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

//! The nonces of MSS's signed requests, each claimed once so that no request is replayed

use std::time::Duration;

use chrono::Utc;
use qrace_backend_db::{Db, DbError};

/// Claims a request's nonce for `ttl`, so that the request cannot be replayed; false if
/// another request claimed it first
pub async fn claim(
    db: &Db,
    device_name: &str,
    nonce: &str,
    ttl: Duration,
) -> Result<bool, DbError> {
    let inserted = db
        .execute(
            "INSERT INTO mss_nonce (device_name, nonce, expires_at) VALUES ($1, $2, $3)",
            &[device_name.into(), nonce.into(), (Utc::now() + ttl).into()],
        )
        .await;
    match inserted {
        Ok(_) => Ok(true),
        Err(error) if error.is_integrity_error() => Ok(false),
        Err(error) => Err(error),
    }
}

/// Deletes the nonces whose requests are now too old to be replayed
pub async fn delete_expired(db: &Db) -> Result<(), DbError> {
    db.execute(
        "DELETE FROM mss_nonce WHERE expires_at < $1",
        &[Utc::now().into()],
    )
    .await?;
    Ok(())
}
