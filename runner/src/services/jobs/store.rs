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

//! The jobs of one device, in the table that the devices sharing a database share

use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::libs::config::pyjson::to_model_json;
use crate::libs::db::sql::{Value, page};
use crate::libs::db::{Db, DbError};
use crate::services::devices;
use crate::services::jobs::job::{Job, JobStatus};

/// Why a job could not be written or read
#[derive(Debug, thiserror::Error)]
pub enum JobError {
    #[error("job_id {0} already exists")]
    Exists(String),
    #[error("'{0}' not found")]
    NotFound(String),
    #[error("job {0} is already {status}", status = .1.as_str())]
    AlreadyEnded(String, JobStatus),
    #[error("the device runs job {0} now: cancel it, and delete it once it has run")]
    Executing(String),
    #[error("job {0} is not encrypted")]
    NotEncrypted(String),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Device(#[from] devices::DevicesError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// The key of a job of an encrypted project, encrypted for the runner while it runs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedKey {
    pub key: String,
    /// the public key of the runner that it is encrypted for
    pub runner: String,
}

/// How a job waits, which it does not say itself
#[derive(Debug, Clone, Default)]
pub struct Queuing {
    /// the project that it is for, in whose bookings it goes first
    pub project_id: Option<String>,
    /// whether it waits for the time outside bookings, also in one of its user's
    pub is_booking_excluded: bool,
    /// the key of a job of an encrypted project
    pub key: Option<SealedKey>,
}

/// The jobs of one device
#[derive(Debug, Clone)]
pub struct JobsStore {
    db: Db,
    device_name: String,
}

/// The row of a device's job
const SELECT_DATA: &str = "SELECT data FROM job WHERE device_name = $1 AND job_id = $2";

const UPDATE: &str = "UPDATE job SET user_id = $1, status = $2, updated_at = $3, data = $4, \
     stage = $5, estimated_duration = $6, created_at = $7 WHERE device_name = $8 AND job_id = $9";

impl JobsStore {
    /// The jobs of the named device in the database
    pub fn new(db: Db, device_name: impl Into<String>) -> Self {
        Self {
            db,
            device_name: device_name.into(),
        }
    }

    /// Whether the device has the job
    pub async fn is_stored(&self, job_id: &str) -> Result<bool, DbError> {
        let rows = self.db.fetch(SELECT_DATA, &self.get_key(job_id)).await?;
        Ok(!rows.is_empty())
    }

    /// Inserts the job, unless the device has one of its id; ``data` is the row's
    /// JSON, as the caller writes it
    pub async fn insert(&self, job: &Job, is_booking_excluded: bool) -> Result<(), JobError> {
        let queuing = Queuing {
            is_booking_excluded,
            ..Queuing::default()
        };
        self.insert_with_file(job, &queuing, || Ok(())).await
    }

    /// Inserts the job as [`JobsStore::insert`] does, to wait as `queuing` says, and has `place_file` put its file where
    /// the workers look for it, only once the id is the job's and before a worker sees the job
    pub async fn insert_with_file(
        &self,
        job: &Job,
        queuing: &Queuing,
        place_file: impl FnOnce() -> std::io::Result<()>,
    ) -> Result<(), JobError> {
        let mut transaction = self.db.begin_immediate().await?;
        let found = transaction
            .fetch(SELECT_DATA, &self.get_key(&job.job_id))
            .await?;
        if !found.is_empty() {
            return Err(JobError::Exists(job.job_id.clone()));
        }
        let mut values = list_column_values(job, Utc::now())?;
        values.extend(self.get_key(&job.job_id));
        let key = queuing.key.as_ref();
        values.push(queuing.is_booking_excluded.into());
        values.push(key.map(|key| key.key.as_str()).into());
        values.push(key.map(|key| key.runner.as_str()).into());
        values.push(queuing.project_id.as_deref().into());
        transaction
            .execute(
                "INSERT INTO job (user_id, status, updated_at, data, stage, \
                 estimated_duration, created_at, device_name, job_id, is_booking_excluded, \
                 sealed_key, sealed_for, project_id) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
                &values,
            )
            .await?;
        place_file()?;
        transaction.commit().await?;
        Ok(())
    }

    /// The job of the id
    pub async fn get_one(&self, job_id: &str) -> Result<Job, JobError> {
        let rows = self.db.fetch(SELECT_DATA, &self.get_key(job_id)).await?;
        let row = rows
            .first()
            .ok_or_else(|| JobError::NotFound(job_id.to_owned()))?;
        Ok(serde_json::from_str(&row.text(0)?)?)
    }

    /// Changes the job; the status of one that has ended stays
    // the caller says what to change as a closure, run once (`FnOnce`), so that the read, the
    // change and the write happen in one transaction
    pub async fn update(
        &self,
        job_id: &str,
        change: impl FnOnce(&mut Job),
    ) -> Result<Job, JobError> {
        self.apply_change(job_id, false, change).await
    }

    /// Changes the job, its ending status among the changes, unless it has already ended
    pub async fn mark_ended(
        &self,
        job_id: &str,
        change: impl FnOnce(&mut Job),
    ) -> Result<Job, JobError> {
        self.apply_change(job_id, true, change).await
    }

    /// Whether the job is of an encrypted project
    pub async fn is_encrypted(&self, job_id: &str) -> Result<bool, DbError> {
        const ENCRYPTED: &str = "SELECT 1 FROM job \
             WHERE device_name = $1 AND job_id = $2 AND sealed_for IS NOT NULL";
        let rows = self.db.fetch(ENCRYPTED, &self.get_key(job_id)).await?;
        Ok(!rows.is_empty())
    }

    /// Gives the job its key again, as a runner that has restarted cannot open the one it had. When the job
    /// was last written stays, so that it does not wait for longer than others
    pub async fn replace_key(&self, job_id: &str, key: &SealedKey) -> Result<(), JobError> {
        let mut values = vec![Value::from(&key.key), Value::from(&key.runner)];
        values.extend(self.get_key(job_id));
        let changed = self
            .db
            .execute(
                "UPDATE job SET sealed_key = $1, sealed_for = $2 \
                 WHERE device_name = $3 AND job_id = $4 AND sealed_for IS NOT NULL",
                &values,
            )
            .await?;
        match changed {
            0 => Err(JobError::NotEncrypted(job_id.to_owned())),
            _ => Ok(()),
        }
    }

    /// Records the folder of the job's experiments in the executor's data
    pub async fn set_experiment_folder(&self, job_id: &str, folder: &str) -> Result<(), JobError> {
        let mut values = vec![Value::from(folder)];
        values.extend(self.get_key(job_id));
        let changed = self
            .db
            .execute(
                "UPDATE job SET experiment_folder = $1 WHERE device_name = $2 AND job_id = $3",
                &values,
            )
            .await?;
        match changed {
            0 => Err(JobError::NotFound(job_id.to_owned())),
            _ => Ok(()),
        }
    }

    /// Deletes the job, if the device has it, and gives the folder of its experiments
    pub async fn delete(&self, job_id: &str) -> Result<Option<PathBuf>, DbError> {
        let mut transaction = self.db.begin_immediate().await?;
        let rows = transaction
            .fetch(
                "SELECT experiment_folder FROM job WHERE device_name = $1 AND job_id = $2",
                &self.get_key(job_id),
            )
            .await?;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        let folder = row.opt_text(0)?.filter(|folder| !folder.is_empty());
        transaction
            .execute(
                "DELETE FROM job WHERE device_name = $1 AND job_id = $2",
                &self.get_key(job_id),
            )
            .await?;
        transaction.commit().await?;
        Ok(folder.map(PathBuf::from))
    }

    /// Deletes the device's jobs that have ended and were last written over `ttl` ago, and
    /// gives their ids and the folders of their experiments
    pub async fn delete_expired(
        &self,
        ttl: Duration,
    ) -> Result<Vec<(String, Option<PathBuf>)>, DbError> {
        const EXPIRED: &str = "device_name = $1 AND status IN ('failed', 'successful', \
                               'cancelled') AND updated_at < $2";
        let values = [(&self.device_name).into(), (Utc::now() - ttl).into()];
        let mut transaction = self.db.begin_immediate().await?;
        let rows = transaction
            .fetch(
                &format!("SELECT job_id, experiment_folder FROM job WHERE {EXPIRED}"),
                &values,
            )
            .await?;
        let mut jobs = Vec::new();
        for row in &rows {
            let folder = row.opt_text(1)?.filter(|folder| !folder.is_empty());
            jobs.push((row.text(0)?, folder.map(PathBuf::from)));
        }
        transaction
            .execute(&format!("DELETE FROM job WHERE {EXPIRED}"), &values)
            .await?;
        transaction.commit().await?;
        Ok(jobs)
    }

    /// Removes the user from the device's jobs, which still expire when they would have
    pub async fn clear_user(&self, user_id: &str) -> Result<(), JobError> {
        let mut transaction = self.db.begin_immediate().await?;
        let rows = transaction
            .fetch(
                "SELECT job_id, data FROM job WHERE device_name = $1 AND user_id = $2",
                &[(&self.device_name).into(), user_id.into()],
            )
            .await?;
        for row in &rows {
            let mut job: Job = serde_json::from_str(&row.text(1)?)?;
            job.user_id = None;
            let mut values = vec![Value::from(&to_model_json(&job)?)];
            values.extend(self.get_key(&row.text(0)?));
            transaction
                .execute(
                    "UPDATE job SET data = $1, user_id = NULL \
                     WHERE device_name = $2 AND job_id = $3",
                    &values,
                )
                .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// The device's jobs of the user and status, least recently written first
    pub async fn find(
        &self,
        user_id: Option<&str>,
        status: Option<JobStatus>,
        skip: i64,
        limit: Option<i64>,
    ) -> Result<Vec<Job>, JobError> {
        let mut sql = String::from("SELECT data FROM job WHERE device_name = $1");
        let mut values = vec![Value::from(&self.device_name)];
        if let Some(user_id) = user_id {
            values.push(user_id.into());
            sql += &format!(" AND user_id = ${}", values.len());
        }
        if let Some(status) = status {
            values.push(status.as_str().into());
            sql += &format!(" AND status = ${}", values.len());
        }
        sql += " ORDER BY updated_at";
        sql += &page(&self.db, skip, limit, &mut values);
        let rows = self.db.fetch(&sql, &values).await?;
        rows.iter()
            .map(|row| Ok(serde_json::from_str(&row.text(0)?)?))
            .collect()
    }

    /// Reads the job, changes it and writes it, in one transaction
    async fn apply_change(
        &self,
        job_id: &str,
        should_refuse_ended: bool,
        change: impl FnOnce(&mut Job),
    ) -> Result<Job, JobError> {
        // immediate, so that no other process writes the job between the read and the write
        let mut transaction = self.db.begin_immediate().await?;
        let rows = transaction
            .fetch(SELECT_DATA, &self.get_key(job_id))
            .await?;
        let row = rows
            .first()
            .ok_or_else(|| JobError::NotFound(job_id.to_owned()))?;
        let mut job: Job = serde_json::from_str(&row.text(0)?)?;
        let status = job.status;
        if should_refuse_ended && status.is_terminal() {
            return Err(JobError::AlreadyEnded(job_id.to_owned(), status));
        }
        change(&mut job);
        if status.is_terminal() {
            job.status = status;
        }
        let mut values = list_column_values(&job, Utc::now())?;
        values.extend(self.get_key(job_id));
        transaction.execute(UPDATE, &values).await?;
        transaction.commit().await?;
        Ok(job)
    }

    /// The values that pick the job's row: its device and id
    fn get_key(&self, job_id: &str) -> [Value; 2] {
        [(&self.device_name).into(), job_id.into()]
    }
}

/// The values of the columns that hold the job, `$1` to `$7`
fn list_column_values(job: &Job, now: DateTime<Utc>) -> Result<Vec<Value>, JobError> {
    let created_at = match job.created_at.as_deref() {
        Some(text) if !text.is_empty() => parse_time(text)?,
        _ => now,
    };
    Ok(vec![
        Value::Text(job.user_id.clone()),
        job.status.as_str().into(),
        now.into(),
        (&to_model_json(job)?).into(),
        job.stage.name().into(),
        job.estimated_duration.into(),
        created_at.into(),
    ])
}

/// A time written with an offset, or without one, which is then UTC
fn parse_time(text: &str) -> Result<DateTime<Utc>, JobError> {
    if let Ok(time) = DateTime::parse_from_rfc3339(text) {
        return Ok(time.to_utc());
    }
    match chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f") {
        Ok(naive) => Ok(naive.and_utc()),
        Err(_) => {
            let error = <serde_json::Error as serde::de::Error>::custom(format!(
                "Invalid isoformat string: '{text}'"
            ));
            Err(error.into())
        }
    }
}
