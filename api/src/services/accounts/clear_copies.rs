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

//! What is still stored in the clear of projects that were encrypted since, until it is encrypted or deleted.

use sqlx::AnyConnection;

use crate::libs::db::Db;
use crate::services::accounts::error::AccountError;

/// The place of a copy that is not at a device.
const CLOUD: &str = "";

/// The jobs of encrypted projects that are in the clear somewhere.
#[derive(Debug, Clone)]
pub struct ClearCopies {
    db: Db,
}

impl ClearCopies {
    /// Those in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// Lists the jobs of a project that the cloud has in the clear.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_here(&self, project_id: &str) -> Result<Vec<String>, AccountError> {
        let statement =
            "SELECT job_id FROM clear_copies WHERE project_id = $1 AND device = $2 ORDER BY job_id";
        Ok(sqlx::query_scalar(statement)
            .bind(project_id)
            .bind(CLOUD)
            .fetch_all(self.db.pool())
            .await?)
    }

    /// Lists the jobs that a device has in the clear, whatever their project.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_at(&self, device: &str) -> Result<Vec<String>, AccountError> {
        let statement = "SELECT job_id FROM clear_copies WHERE device = $1 ORDER BY job_id";
        Ok(sqlx::query_scalar(statement)
            .bind(device)
            .fetch_all(self.db.pool())
            .await?)
    }

    /// Lists the devices that have jobs of a project in the clear.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_devices(&self, project_id: &str) -> Result<Vec<String>, AccountError> {
        let statement = "SELECT DISTINCT device FROM clear_copies WHERE project_id = $1 AND device <> $2 ORDER BY device";
        Ok(sqlx::query_scalar(statement)
            .bind(project_id)
            .bind(CLOUD)
            .fetch_all(self.db.pool())
            .await?)
    }

    /// Lists the jobs that the cloud has in the clear though their project was deleted, so that nobody is left to encrypt them.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_closed(&self) -> Result<Vec<String>, AccountError> {
        let statement = "SELECT job_id FROM clear_copies WHERE device = $1 AND project_id NOT IN (SELECT id FROM projects)";
        Ok(sqlx::query_scalar(statement)
            .bind(CLOUD)
            .fetch_all(self.db.pool())
            .await?)
    }

    /// Notes that the cloud has a job of an encrypted project in the clear.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn note_here(&self, project_id: &str, job_id: &str) -> Result<(), AccountError> {
        let mut connection = self.db.pool().acquire().await?;
        note_clear_copy(&mut connection, project_id, job_id, None).await
    }

    /// Notes that the cloud has a job in the clear no longer, or a device if there is one.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn forget(&self, job_id: &str, device: Option<&str>) -> Result<(), AccountError> {
        sqlx::query("DELETE FROM clear_copies WHERE job_id = $1 AND device = $2")
            .bind(job_id)
            .bind(device.unwrap_or(CLOUD))
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// Waits no more for the devices that were deleted.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn leave_deleted_devices(&self) -> Result<(), AccountError> {
        sqlx::query(
            "DELETE FROM clear_copies WHERE device <> $1 AND device NOT IN (SELECT name FROM devices)",
        )
        .bind(CLOUD)
        .execute(self.db.pool())
        .await?;
        Ok(())
    }
}

/// Notes that the cloud has a job of an encrypted project in the clear, and its device too if there is one.
///
/// # Errors
///
/// Fails if the database does.
pub(crate) async fn note_clear_copy(
    connection: &mut AnyConnection,
    project_id: &str,
    job_id: &str,
    device: Option<&str>,
) -> Result<(), AccountError> {
    for place in [Some(CLOUD), device].into_iter().flatten() {
        sqlx::query(
            "INSERT INTO clear_copies (job_id, project_id, device) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        )
        .bind(job_id)
        .bind(project_id)
        .bind(place)
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// Forgets what is in the clear of a project that is encrypted no longer.
pub(super) async fn forget_clear_copies(
    connection: &mut AnyConnection,
    project_id: &str,
) -> Result<(), AccountError> {
    sqlx::query("DELETE FROM clear_copies WHERE project_id = $1")
        .bind(project_id)
        .execute(connection)
        .await?;
    Ok(())
}
