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

//! Whether a device is switched off, in which state its workers run nothing

use qrace_backend_db::{Db, DbError};

/// Whether the device is switched off
pub async fn is_off(db: &Db, device_name: &str) -> Result<bool, DbError> {
    let rows = db
        .fetch(
            "SELECT device_name FROM switched_off_device WHERE device_name = $1",
            &[device_name.into()],
        )
        .await?;
    Ok(!rows.is_empty())
}

/// Switches the device off
pub async fn turn_off(db: &Db, device_name: &str) -> Result<(), DbError> {
    db.execute(
        "INSERT INTO switched_off_device (device_name) VALUES ($1) \
         ON CONFLICT (device_name) DO NOTHING",
        &[device_name.into()],
    )
    .await?;
    Ok(())
}

/// Switches the device on
pub async fn turn_on(db: &Db, device_name: &str) -> Result<(), DbError> {
    db.execute(
        "DELETE FROM switched_off_device WHERE device_name = $1",
        &[device_name.into()],
    )
    .await?;
    Ok(())
}
