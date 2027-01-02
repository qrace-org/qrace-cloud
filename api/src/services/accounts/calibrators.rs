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

//! Who may calibrate which device.

use std::collections::HashMap;

use chrono::Utc;
use sqlx::{Any, Row, Transaction};

use crate::libs::db::Db;
use crate::libs::db::time::to_millis;
use crate::services::accounts::error::AccountError;

/// The bookings that a device is to cancel.
#[derive(Debug, Clone, PartialEq)]
pub enum Cancellation {
    /// Those for calibration of the user of this id, who may no longer calibrate it.
    Calibration(String),
    /// Those for the project of this id, which is deleted.
    Project(String),
}

/// The users who may calibrate a device, as a database has them, and what the devices have yet to hear of that.
#[derive(Debug, Clone)]
pub struct Calibrators {
    db: Db,
}

impl Cancellation {
    /// The word for its kind in the database, and the id.
    fn split(&self) -> (&'static str, &str) {
        match self {
            Self::Calibration(id) => ("calibration", id),
            Self::Project(id) => ("project", id),
        }
    }
}

impl Calibrators {
    /// The leaves in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// Whether a user may calibrate a device.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn may_calibrate(&self, user_id: &str, device: &str) -> Result<bool, AccountError> {
        let found = sqlx::query("SELECT 1 FROM calibrators WHERE user_id = $1 AND device = $2")
            .bind(user_id)
            .bind(device)
            .fetch_optional(self.db.pool())
            .await?;
        Ok(found.is_some())
    }

    /// Lists the devices that users may calibrate, by the id of the user. One who may calibrate none is not there.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_devices(
        &self,
        user_ids: &[&str],
    ) -> Result<HashMap<String, Vec<String>>, AccountError> {
        let mut devices: HashMap<String, Vec<String>> = HashMap::new();
        if user_ids.is_empty() {
            return Ok(devices);
        }
        let places: Vec<String> = (1..=user_ids.len()).map(|n| format!("${n}")).collect();
        let statement = format!(
            "SELECT user_id, device FROM calibrators WHERE user_id IN ({}) ORDER BY device",
            places.join(", ")
        );
        let mut query = sqlx::query(sqlx::AssertSqlSafe(statement));
        for user_id in user_ids {
            query = query.bind(*user_id);
        }
        for row in query.fetch_all(self.db.pool()).await? {
            let device = row.try_get("device")?;
            devices
                .entry(row.try_get("user_id")?)
                .or_default()
                .push(device);
        }
        Ok(devices)
    }

    /// Lets a user calibrate a device, and says whether they could not before.
    ///
    /// # Errors
    ///
    /// Fails if there is no such user or device.
    pub async fn grant(&self, user_id: &str, device: &str) -> Result<bool, AccountError> {
        let mut transaction = self.db.begin().await?;
        for (what, statement) in [
            ("user", "SELECT 1 FROM users WHERE id = $1"),
            ("device", "SELECT 1 FROM devices WHERE name = $1"),
        ] {
            let id = if what == "user" { user_id } else { device };
            let found = sqlx::query(statement).bind(id);
            if found.fetch_optional(&mut *transaction).await?.is_none() {
                return Err(AccountError::NotFound(what));
            }
        }
        let is_new = insert_calibrator(&mut transaction, user_id, device).await?;
        transaction.commit().await?;
        Ok(is_new)
    }

    /// Lets a user calibrate a device no more, and notes that the device is to cancel their bookings for that. Returns the ids of
    /// their requests for the approval of such bookings, which end.
    ///
    /// # Errors
    ///
    /// Fails if they could not calibrate it.
    pub async fn take_back(
        &self,
        user_id: &str,
        device: &str,
    ) -> Result<Vec<String>, AccountError> {
        let mut transaction = self.db.begin().await?;
        let deleted = sqlx::query("DELETE FROM calibrators WHERE user_id = $1 AND device = $2")
            .bind(user_id)
            .bind(device)
            .execute(&mut *transaction)
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(AccountError::NotFound("such leave"));
        }
        let what = Cancellation::Calibration(user_id.to_owned());
        insert_cancellation(&mut transaction, &what, Some(device)).await?;
        let ended = sqlx::query_scalar(
            "UPDATE requests SET status = 'withdrawn', decided_at = $1 \
             WHERE user_id = $2 AND device = $3 AND kind = 'booking' AND status = 'pending' RETURNING id",
        )
        .bind(to_millis(Utc::now()))
        .bind(user_id)
        .bind(device)
        .fetch_all(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(ended)
    }

    /// Lists what a device has yet to cancel, what it waits for longest first.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_cancellations(
        &self,
        device: &str,
    ) -> Result<Vec<Cancellation>, AccountError> {
        let rows = sqlx::query(
            "SELECT kind, subject_id FROM device_cancellations WHERE device = $1 ORDER BY requested_at, subject_id",
        )
        .bind(device)
        .fetch_all(self.db.pool())
        .await?;
        let read = |row: &sqlx::any::AnyRow| {
            let id = row.try_get("subject_id")?;
            Ok(match row.try_get::<String, _>("kind")?.as_str() {
                "project" => Cancellation::Project(id),
                _ => Cancellation::Calibration(id),
            })
        };
        Ok(rows.iter().map(read).collect::<Result<_, sqlx::Error>>()?)
    }

    /// Notes that a device has cancelled what it was to.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn note_cancelled(
        &self,
        device: &str,
        what: &Cancellation,
    ) -> Result<(), AccountError> {
        let mut transaction = self.db.begin().await?;
        delete_cancellation(&mut transaction, what, device).await?;
        transaction.commit().await?;
        Ok(())
    }
}

/// Lets a user calibrate a device, and says whether they could not before. What the device has yet to cancel
/// of before it cancels all the same, as they were told.
pub(super) async fn insert_calibrator(
    transaction: &mut Transaction<'static, Any>,
    user_id: &str,
    device: &str,
) -> Result<bool, AccountError> {
    let inserted = sqlx::query(
        "INSERT INTO calibrators (user_id, device, granted_at) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(device)
    .bind(to_millis(Utc::now()))
    .execute(&mut **transaction)
    .await?;
    Ok(inserted.rows_affected() > 0)
}

/// Notes that a device is to cancel bookings, or each device if none is named.
pub(super) async fn insert_cancellation(
    transaction: &mut Transaction<'static, Any>,
    what: &Cancellation,
    device: Option<&str>,
) -> Result<(), AccountError> {
    let (kind, id) = what.split();
    sqlx::query(
        "INSERT INTO device_cancellations (device, kind, subject_id, requested_at) \
         SELECT name, $1, $2, $3 FROM devices WHERE $4 = '' OR name = $4 ON CONFLICT DO NOTHING",
    )
    .bind(kind)
    .bind(id)
    .bind(to_millis(Utc::now()))
    .bind(device.unwrap_or_default())
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn delete_cancellation(
    transaction: &mut Transaction<'static, Any>,
    what: &Cancellation,
    device: &str,
) -> Result<(), AccountError> {
    let (kind, id) = what.split();
    sqlx::query(
        "DELETE FROM device_cancellations WHERE device = $1 AND kind = $2 AND subject_id = $3",
    )
    .bind(device)
    .bind(kind)
    .bind(id)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}
