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
//! Users who are forgotten, for good.

use chrono::{DateTime, Utc};
use sqlx::{Any, Row, Transaction};

use crate::libs::db::Db;
use crate::libs::db::time::to_millis;
use crate::services::accounts::error::AccountError;
use crate::services::accounts::users::{User, check_admin_is_left, lock_admins, read_user};

/// The users that a database is to forget.
///
/// It takes several steps, of which any may fail: one [`begin`](Self::begin)s, removes what others keep of the user, and
/// [`finish`](Self::finish)es. Whatever was begun is listed until it is done.
#[derive(Debug, Clone)]
pub struct Erasures {
    db: Db,
}

impl Erasures {
    /// The erasures in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// Shuts a user out, and notes that they are to be forgotten here and at the devices. With `unused_since`, one who has been
    /// here after that time stays.
    ///
    /// # Errors
    ///
    /// Fails if there is no such user, if they own a project that others may need, or if they are the last administrator.
    pub async fn begin(
        &self,
        user_id: &str,
        devices: &[String],
        unused_since: Option<DateTime<Utc>>,
    ) -> Result<(), AccountError> {
        let now = to_millis(Utc::now());
        let mut transaction = self.db.begin().await?;
        lock_admins(&mut transaction).await?;
        let is_admin: Option<i64> = sqlx::query_scalar(
            "UPDATE users SET is_active = 0 WHERE id = $1 AND last_active_at <= $2 RETURNING is_admin",
        )
        .bind(user_id)
        .bind(unused_since.map_or(i64::MAX, to_millis))
        .fetch_optional(&mut *transaction)
        .await?;
        if is_admin.ok_or(AccountError::NotFound("user"))? != 0 {
            check_admin_is_left(&mut transaction).await?;
        }
        check_owns_nothing(&mut transaction, user_id).await?;
        sqlx::query(
            "INSERT INTO erasures (user_id, requested_at) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(now)
        .execute(&mut *transaction)
        .await?;
        for device in devices {
            sqlx::query(
                "INSERT INTO device_erasures (user_id, device, requested_at) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
            )
            .bind(user_id)
            .bind(device)
            .bind(now)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Forgets a user with all that belongs to them, and their own project.
    ///
    /// # Errors
    ///
    /// Fails if they have become the owner of another project since.
    pub async fn finish(&self, user_id: &str) -> Result<(), AccountError> {
        let mut transaction = self.db.begin().await?;
        check_owns_nothing(&mut transaction, user_id).await?;
        for statement in [
            "DELETE FROM projects WHERE owner_id = $1",
            "DELETE FROM users WHERE id = $1",
        ] {
            sqlx::query(statement)
                .bind(user_id)
                .execute(&mut *transaction)
                .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// The ids of the users who are not forgotten yet, though that was begun.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_begun(&self) -> Result<Vec<String>, AccountError> {
        Ok(
            sqlx::query_scalar("SELECT user_id FROM erasures ORDER BY requested_at, user_id")
                .fetch_all(self.db.pool())
                .await?,
        )
    }

    /// The ids of the users that a device has yet to forget, once they are forgotten here: until then, one of their jobs may
    /// still name them to it.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_at_device(&self, device: &str) -> Result<Vec<String>, AccountError> {
        let statement = "SELECT user_id FROM device_erasures WHERE device = $1 AND user_id NOT IN (SELECT user_id FROM erasures) \
             ORDER BY requested_at, user_id";
        Ok(sqlx::query_scalar(statement)
            .bind(device)
            .fetch_all(self.db.pool())
            .await?)
    }

    /// Notes that a device has forgotten a user.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn note_forgotten(&self, device: &str, user_id: &str) -> Result<(), AccountError> {
        sqlx::query("DELETE FROM device_erasures WHERE device = $1 AND user_id = $2")
            .bind(device)
            .bind(user_id)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// Expects nothing more of devices that were deleted.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn leave_deleted_devices(&self) -> Result<(), AccountError> {
        sqlx::query("DELETE FROM device_erasures WHERE device NOT IN (SELECT name FROM devices)")
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// Finds the users who have not been here since a time. One who is shut out stays so, and an administrator is needed.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_unused(&self, since: DateTime<Utc>) -> Result<Vec<User>, AccountError> {
        let rows = sqlx::query(
            "SELECT * FROM users WHERE last_active_at < $1 AND is_admin = 0 AND is_active = 1 ORDER BY last_active_at, id",
        )
        .bind(to_millis(since))
        .fetch_all(self.db.pool())
        .await?;
        Ok(rows.iter().map(read_user).collect::<Result<_, _>>()?)
    }
}

/// Refuses to forget the owner of a project that others may need.
async fn check_owns_nothing(
    transaction: &mut Transaction<'static, Any>,
    user_id: &str,
) -> Result<(), AccountError> {
    let rows = sqlx::query(
        "SELECT name FROM projects WHERE owner_id = $1 AND is_personal = 0 ORDER BY name",
    )
    .bind(user_id)
    .fetch_all(&mut **transaction)
    .await?;
    let names: Vec<String> = rows
        .iter()
        .map(|row| row.try_get("name"))
        .collect::<Result<_, _>>()?;
    if names.is_empty() {
        return Ok(());
    }
    Err(AccountError::Conflict(format!(
        "these projects need another owner first, or are to be deleted: {}",
        names.join(", ")
    )))
}
