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
//! What jobs did, without whose they were or what they ran.

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::Row;
use sqlx::any::AnyRow;

use crate::libs::db::time::{from_millis, to_millis};
use crate::services::jobs::error::JobError;
use crate::services::jobs::job::{JobShape, JobStatus, Timestamps};
use crate::services::jobs::store::{Jobs, to_seconds};

/// How long a change is kept back, so that none that was begun before it comes after it.
const SETTLING: TimeDelta = TimeDelta::seconds(10);

/// What a job did.
#[derive(Debug, Clone)]
pub struct JobStatistics {
    pub job_id: String,
    /// Stands for the user everywhere in the statistics. None once they are gone, and for one who does not want to be told
    /// apart.
    pub user: Option<String>,
    /// Stands for the project, and is there when that of the user is.
    pub project: Option<String>,
    pub device: String,
    pub calibration_date: Option<String>,
    pub status: JobStatus,
    pub shape: JobShape,
    pub timestamps: Option<Timestamps>,
    pub qpu_seconds: Option<f64>,
    pub created_at: DateTime<Utc>,
    pub changed_at: DateTime<Utc>,
}

impl Jobs {
    /// Lists what jobs did, in the order in which they last changed, from after the change of one job at a time.
    ///
    /// Whoever begins with the last of one list where the next goes on misses nothing, and sees a job again when it has
    /// changed.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_statistics(
        &self,
        since: DateTime<Utc>,
        after: &str,
        limit: i64,
    ) -> Result<Vec<JobStatistics>, JobError> {
        let rows = sqlx::query(
            "SELECT jobs.id, device, calibration_date, status, circuit_count, shots, meas_level, meas_return, timestamps, \
             jobs.qpu_us, jobs.created_at, updated_at, \
             CASE WHEN is_in_statistics = 1 THEN users.pseudonym END AS user_pseudonym, \
             CASE WHEN is_in_statistics = 1 THEN projects.pseudonym END AS project_pseudonym \
             FROM jobs LEFT JOIN users ON users.id = user_id LEFT JOIN projects ON projects.id = project_id \
             WHERE (updated_at > $1 OR (updated_at = $1 AND jobs.id > $2)) AND updated_at <= $3 \
             ORDER BY updated_at, jobs.id LIMIT $4",
        )
        .bind(to_millis(since))
        .bind(after)
        .bind(to_millis(Utc::now() - SETTLING))
        .bind(limit)
        .fetch_all(self.db().pool())
        .await?;
        rows.iter().map(read_statistics).collect()
    }
}

/// What a job did, from its row. What this version of the cloud cannot read is left out.
fn read_statistics(row: &AnyRow) -> Result<JobStatistics, JobError> {
    let status: String = row.try_get("status")?;
    let timestamps: Option<String> = row.try_get("timestamps")?;
    Ok(JobStatistics {
        job_id: row.try_get("id")?,
        user: row.try_get("user_pseudonym")?,
        project: row.try_get("project_pseudonym")?,
        device: row.try_get("device")?,
        calibration_date: row.try_get("calibration_date")?,
        status: JobStatus::from_name(&status).unwrap_or(JobStatus::Failed),
        shape: JobShape {
            circuit_name: None,
            circuit_count: row.try_get("circuit_count")?,
            shots: row.try_get("shots")?,
            meas_level: row.try_get("meas_level")?,
            meas_return: row.try_get("meas_return")?,
        },
        timestamps: timestamps.and_then(|text| serde_json::from_str(&text).ok()),
        qpu_seconds: row.try_get::<Option<i64>, _>("qpu_us")?.map(to_seconds),
        created_at: from_millis(row.try_get("created_at")?),
        changed_at: from_millis(row.try_get("updated_at")?),
    })
}
