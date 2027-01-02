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

//! What a cloud knows of its jobs.

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::any::AnyRow;
use sqlx::{AnyConnection, Row};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::libs::crypto::{JobKey, JobPart};
use crate::libs::db::Db;
use crate::libs::db::time::{from_millis, to_millis};
use crate::services::accounts::{OpenProject, Projects, generate_secret, hash_secret};
use crate::services::devices::RunnerKey;
use crate::services::jobs::error::JobError;
use crate::services::jobs::job::{
    Data, Delivery, Job, JobShape, JobSource, JobStatus, JobUpdate, Reason,
};
use crate::services::jobs::seal::JobSeal;

/// What the token of a job begins with, by which it is told from that of a project.
const TOKEN_PREFIX: &str = "qrace_job_";
/// What the token of an encrypted job begins with, so that nobody makes its program send circuits in the clear by taking the key
/// from the database.
const SEALED_TOKEN_PREFIX: &str = "qrace_job_sealed_";
const MICROSECONDS: f64 = 1e6;
/// The time that a project has for each job which has not ended, but for one: how long that one runs is not known before.
const MIN_TIME_PER_JOB_US: i64 = 10_000_000;
/// How much news may wait for one who watches.
const MAX_UNSEEN: usize = 1024;
/// Every column but the result, which may be long.
const SHORT_COLUMNS: &str = "id, device, twin_of, project_id, user_id, calibration_date, is_pulse_allowed, circuit_name, circuit_count, shots, \
     meas_level, meas_return, file_id, file_version_id, status, reason, CAST(NULL AS TEXT) AS result, timestamps, qpu_us, delivery, data, created_at, updated_at, \
     sealed_key, token_key, sealed_runner, given_to, sealed_reason";
pub(super) const HAS_NOT_ENDED: &str = "status IN ('pending', 'executing')";

/// A job to be.
#[derive(Debug, Clone)]
pub struct NewJob<'a> {
    pub device: &'a str,
    /// The real device, if that is its digital twin.
    pub twin_of: Option<&'a str>,
    /// The runner of the device. A project that is encrypted needs it.
    pub runner: Option<&'a RunnerKey>,
    pub project: &'a OpenProject,
    pub user_id: &'a str,
    pub calibration_date: Option<&'a str>,
    pub is_pulse_allowed: bool,
    pub source: Option<JobSource>,
}

/// Which jobs. What is `None` leaves none out.
#[derive(Debug, Clone, Default)]
pub struct JobFilter<'a> {
    pub user_id: Option<&'a str>,
    pub project_id: Option<&'a str>,
    pub device: Option<&'a str>,
    pub status: Option<JobStatus>,
}

/// A job that has come further.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobNews {
    pub job_id: String,
    pub user_id: String,
}

/// The jobs that a database holds.
#[derive(Debug, Clone)]
pub struct Jobs {
    db: Db,
    news: broadcast::Sender<JobNews>,
}

impl Jobs {
    /// The jobs in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self {
            db,
            news: broadcast::Sender::new(MAX_UNSEEN),
        }
    }

    /// The database that they are in.
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    /// The jobs that come further, from now on.
    #[must_use]
    pub fn watch(&self) -> broadcast::Receiver<JobNews> {
        self.news.subscribe()
    }

    /// Tells those who watch that a job of a user has come further.
    fn tell_of(&self, job_id: &str, user_id: Option<String>) {
        if let Some(user_id) = user_id {
            let job_id = job_id.to_owned();
            // It fails if nobody watches.
            let _ = self.news.send(JobNews { job_id, user_id });
        }
    }

    /// Creates a job, and gives the token that is for it alone, which is not kept. A project may have `max_open` jobs that
    /// have not ended, and fewer when it has little time left. It gets no further one once its files here have `max_bytes`.
    ///
    /// # Errors
    ///
    /// Fails if the project has too many, or is gone.
    pub async fn create(
        &self,
        new: &NewJob<'_>,
        max_open: i64,
        max_bytes: i64,
    ) -> Result<(Job, String), JobError> {
        let prefix = if new.project.is_encrypted() {
            SEALED_TOKEN_PREFIX
        } else {
            TOKEN_PREFIX
        };
        let token = format!("{prefix}{}", generate_secret());
        let id = Uuid::new_v4().to_string();
        let now = to_millis(Utc::now());
        let project_id = new.project.id();
        let seal = make_seal(new, &id, &token)?;
        let mut transaction = self.db.begin().await?;
        // Changes nothing, but another job of the project waits until this one is counted.
        sqlx::query("UPDATE projects SET is_active = is_active WHERE id = $1")
            .bind(project_id)
            .execute(&mut *transaction)
            .await?;
        new.project.check_current(&mut transaction).await?;
        check_room(&mut transaction, project_id, max_bytes).await?;
        let open = format!("(SELECT COUNT(*) FROM jobs WHERE project_id = $8 AND {HAS_NOT_ENDED})");
        let statement = format!(
            "INSERT INTO jobs (id, device, project_id, user_id, token_hash, calibration_date, is_pulse_allowed, \
             file_id, file_version_id, sealed_key, token_key, sealed_runner, twin_of, status, delivery, data, created_at, updated_at) \
             SELECT $1, $2, projects.id, $3, $4, $5, $6, $10, $11, $12, $13, $14, $15, 'pending', 'awaited', 'none', $7, $7 FROM projects \
             WHERE projects.id = $8 AND {open} < $9 AND {open} <= qpu_us / {MIN_TIME_PER_JOB_US}"
        );
        let inserted = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(&id)
            .bind(new.device)
            .bind(new.user_id)
            .bind(hash_secret(&token))
            .bind(new.calibration_date)
            .bind(i64::from(new.is_pulse_allowed))
            .bind(now)
            .bind(project_id)
            .bind(max_open)
            .bind(new.source.as_ref().map(|source| &source.file_id))
            .bind(new.source.as_ref().map(|source| &source.version_id))
            .bind(seal.as_ref().map(|seal| &seal.by_project))
            .bind(seal.as_ref().map(|seal| &seal.by_token))
            .bind(seal.as_ref().map(|seal| &seal.runner))
            .bind(new.twin_of)
            .execute(&mut *transaction)
            .await?;
        if inserted.rows_affected() == 0 {
            return Err(JobError::Conflict(
                "the project has as many jobs that have not ended as it may, or as its time allows: wait for one, or cancel one"
                    .to_owned(),
            ));
        }
        transaction.commit().await?;
        Ok((self.get(&id).await?, token))
    }

    /// Gets a job with its result.
    ///
    /// # Errors
    ///
    /// Fails if there is none.
    pub async fn get(&self, id: &str) -> Result<Job, JobError> {
        let row = sqlx::query("SELECT * FROM jobs WHERE id = $1")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await?;
        read_job(&row.ok_or(JobError::NotFound("job"))?)
    }

    /// Fails unless the project of a job may still run it, and its user may still run jobs for the project.
    ///
    /// # Errors
    ///
    /// Says what has changed since the job was created.
    pub(crate) async fn check_may_run(&self, job: &Job) -> Result<(), JobError> {
        let (Some(user_id), Some(project_id)) = (&job.user_id, &job.project_id) else {
            return Err(JobError::NotFound("project"));
        };
        let projects = Projects::new(self.db.clone());
        projects.get_to_run(user_id, project_id).await?;
        Ok(())
    }

    /// Finds the job that a token is for, without its result, if the user who sent it may still get in.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_by_token(&self, token: &str) -> Result<Option<Job>, JobError> {
        if !token.starts_with(TOKEN_PREFIX) {
            return Ok(None);
        }
        let statement = format!(
            "SELECT {SHORT_COLUMNS} FROM jobs WHERE token_hash = $1 \
             AND user_id IN (SELECT id FROM users WHERE is_active = 1)"
        );
        let row = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(hash_secret(token))
            .fetch_optional(self.db.pool())
            .await?;
        let job = row.as_ref().map(read_job).transpose()?;
        match job {
            // Its project may have been encrypted after it ended, or the other way round.
            Some(job)
                if token.starts_with(SEALED_TOKEN_PREFIX) != job.is_encrypted()
                    && !job.status.has_ended() =>
            {
                Err(JobError::Broken(format!("the job {}", job.id)))
            }
            job => Ok(job),
        }
    }

    /// Lists jobs without their results, the newest first.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list(
        &self,
        filter: &JobFilter<'_>,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<Job>, JobError> {
        let statement = format!(
            "SELECT {SHORT_COLUMNS} FROM jobs WHERE ($1 = '' OR user_id = $1) AND ($2 = '' OR project_id = $2) \
             AND ($3 = '' OR device = $3) AND ($4 = '' OR status = $4) ORDER BY created_at DESC, id LIMIT $5 OFFSET $6"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(filter.user_id.unwrap_or_default())
            .bind(filter.project_id.unwrap_or_default())
            .bind(filter.device.unwrap_or_default())
            .bind(filter.status.map(JobStatus::name).unwrap_or_default())
            .bind(limit)
            .bind(skip)
            .fetch_all(self.db.pool())
            .await?;
        rows.iter().map(read_job).collect()
    }

    /// Keeps what a device tells of one of its jobs, and takes the time that it ran from its project, once. A job that has
    /// ended stays as it ended. All that a device ran since the job is there took no longer than that.
    ///
    /// # Errors
    ///
    /// Fails if the device has no such job.
    pub async fn apply(&self, device: &str, update: &JobUpdate) -> Result<(), JobError> {
        let reason = match update.status {
            JobStatus::Failed => update.failure_reason.as_deref(),
            JobStatus::Cancelled => update.cancellation_reason.as_deref(),
            _ => None,
        };
        let timestamps = update.timestamps.as_ref().map(|timestamps| {
            serde_json::to_string(timestamps).expect("timestamps are plain data")
        });
        let has_data = update.status == JobStatus::Successful;
        let mut transaction = self.db.begin().await?;
        // Changes nothing, but another job of the device waits until the time of this one is counted.
        sqlx::query("UPDATE devices SET name = name WHERE name = $1")
            .bind(device)
            .execute(&mut *transaction)
            .await?;
        let statement = format!(
            "UPDATE jobs SET status = $1, reason = CASE WHEN token_key = '' THEN reason ELSE COALESCE($2, reason) END, \
             result = COALESCE(CASE WHEN sealed_key IS NULL THEN $3 WHEN token_key <> '' THEN $9 END, result), \
             sealed_reason = CASE WHEN token_key <> '' THEN COALESCE($10, sealed_reason) ELSE sealed_reason END, timestamps = COALESCE($4, timestamps), delivery = 'delivered', \
             data = CASE WHEN data = 'none' AND $5 = 1 THEN 'remote' ELSE data END, updated_at = $6 \
             WHERE id = $7 AND device = $8 AND ({HAS_NOT_ENDED} OR status = $1)"
        );
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(update.status.name())
            .bind(reason.map(drop_nul))
            .bind(update.result.as_ref().map(|result| result.get()))
            .bind(timestamps)
            .bind(i64::from(has_data))
            .bind(to_millis(Utc::now()))
            .bind(&update.job_id)
            .bind(device)
            .bind(&update.sealed_result)
            .bind(&update.sealed_reason)
            .execute(&mut *transaction)
            .await?;
        let row = sqlx::query(
            "SELECT project_id, user_id, created_at FROM jobs WHERE id = $1 AND device = $2",
        )
        .bind(&update.job_id)
        .bind(device)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or(JobError::NotFound("job"))?;
        let project_id: Option<String> = row.try_get("project_id")?;
        if let Some(seconds) = update.actual_duration.filter(|seconds| *seconds >= 0.0) {
            let created_at = row.try_get("created_at")?;
            let left = get_time_left(&mut transaction, device, created_at).await?;
            let seconds = seconds.min(left);
            let charged = sqlx::query(
                "UPDATE jobs SET qpu_us = $1, updated_at = $2, charged_at = $2 WHERE id = $3 AND qpu_us IS NULL",
            )
            .bind(to_microseconds(seconds))
            .bind(to_millis(Utc::now()))
            .bind(&update.job_id)
            .execute(&mut *transaction)
            .await?;
            if let (1, Some(project_id)) = (charged.rows_affected(), project_id) {
                Projects::charge(&mut transaction, &project_id, seconds).await?;
            }
        }
        transaction.commit().await?;
        self.tell_of(&update.job_id, row.try_get("user_id")?);
        Ok(())
    }

    /// Ends a job that its device does not run, or not any more.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn end(
        &self,
        id: &str,
        status: JobStatus,
        reason: impl Into<Reason>,
    ) -> Result<(), JobError> {
        let reason = reason.into();
        let (reason, sealed_reason) = reason.split();
        let statement = format!(
            "UPDATE jobs SET status = $1, reason = $2, updated_at = $3, sealed_reason = $5 WHERE id = $4 AND {HAS_NOT_ENDED} \
             RETURNING user_id"
        );
        let user_id: Option<Option<String>> = sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
            .bind(status.name())
            .bind(reason.map(drop_nul))
            .bind(to_millis(Utc::now()))
            .bind(id)
            .bind(sealed_reason)
            .fetch_optional(self.db.pool())
            .await?;
        self.tell_of(id, user_id.flatten());
        Ok(())
    }

    /// Fails the open jobs of devices that were deleted. All jobs of these are only here from then on, with what is here of them.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn leave_deleted_devices(&self) -> Result<(), JobError> {
        let is_orphan = "device NOT IN (SELECT name FROM devices)";
        let mut transaction = self.db.begin().await?;
        let end = format!(
            "UPDATE jobs SET status = 'failed', reason = 'the device was deleted', updated_at = $1 \
             WHERE {is_orphan} AND {HAS_NOT_ENDED} RETURNING id, user_id"
        );
        let failed = sqlx::query(sqlx::AssertSqlSafe(end))
            .bind(to_millis(Utc::now()))
            .fetch_all(&mut *transaction)
            .await?;
        let leave = format!(
            "UPDATE jobs SET delivery = 'kept', data = CASE WHEN data = 'remote' THEN 'missing' ELSE data END \
             WHERE {is_orphan} AND (delivery <> 'kept' OR data = 'remote')"
        );
        sqlx::query(sqlx::AssertSqlSafe(leave))
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        for row in failed {
            self.tell_of(row.try_get("id")?, row.try_get("user_id")?);
        }
        Ok(())
    }

    /// Fails a job that its device does not have.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub(crate) async fn refuse(&self, id: &str, reason: impl Into<Reason>) -> Result<(), JobError> {
        let reason = reason.into();
        let (reason, sealed_reason) = reason.split();
        let statement = format!(
            "UPDATE jobs SET status = 'failed', reason = $1, sealed_reason = $4, delivery = 'kept', updated_at = $2 \
             WHERE id = $3 AND {HAS_NOT_ENDED} RETURNING user_id"
        );
        let user_id: Option<Option<String>> = sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
            .bind(reason.map(drop_nul))
            .bind(to_millis(Utc::now()))
            .bind(id)
            .bind(sealed_reason)
            .fetch_optional(self.db.pool())
            .await?;
        self.tell_of(id, user_id.flatten());
        Ok(())
    }

    /// Notes where the file of a job's circuits is now. Gives whether it was where it was thought to be, and the job has
    /// not ended. Otherwise nothing changes.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn set_delivery(
        &self,
        id: &str,
        from: Delivery,
        to: Delivery,
    ) -> Result<bool, JobError> {
        let statement = format!(
            "UPDATE jobs SET delivery = $1, updated_at = $2 WHERE id = $3 AND delivery = $4 AND {HAS_NOT_ENDED}"
        );
        let updated = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(to.name())
            .bind(to_millis(Utc::now()))
            .bind(id)
            .bind(from.name())
            .execute(self.db.pool())
            .await?;
        Ok(updated.rows_affected() > 0)
    }

    /// Notes what the circuits of a job are like, and the length of their file.
    pub(crate) async fn set_shape(
        &self,
        id: &str,
        shape: &JobShape,
        bytes: usize,
    ) -> Result<(), JobError> {
        sqlx::query(
            "UPDATE jobs SET circuit_count = $1, shots = $2, meas_level = $3, meas_return = $4, kept_bytes = $5, \
             circuit_name = $6 WHERE id = $7",
        )
        .bind(shape.circuit_count)
        .bind(shape.shots)
        .bind(shape.meas_level)
        .bind(shape.meas_return.as_deref().map(drop_nul))
        .bind(to_bigint(bytes))
        .bind(shape.circuit_name.as_deref().map(drop_nul))
        .bind(id)
        .execute(self.db.pool())
        .await?;
        Ok(())
    }

    /// Notes the public key for which a runner was given the key of a job.
    pub(crate) async fn set_given(&self, id: &str, public_key: &str) -> Result<(), JobError> {
        let statement = "UPDATE jobs SET given_to = $1 WHERE id = $2 RETURNING user_id";
        let user_id: Option<Option<String>> = sqlx::query_scalar(statement)
            .bind(public_key)
            .bind(id)
            .fetch_optional(self.db.pool())
            .await?;
        self.tell_of(id, user_id.flatten());
        Ok(())
    }

    /// The jobs of an encrypted project that their devices have and that have not ended, the oldest first, without their results.
    pub(crate) async fn find_given(&self, project_id: &str) -> Result<Vec<Job>, JobError> {
        let statement = format!(
            "SELECT {SHORT_COLUMNS} FROM jobs WHERE project_id = $1 AND given_to IS NOT NULL AND {HAS_NOT_ENDED} \
             ORDER BY created_at, id"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(project_id)
            .fetch_all(self.db.pool())
            .await?;
        rows.iter().map(read_job).collect()
    }

    /// The encrypted jobs whose project was deleted, and which still have something that nobody opens any more.
    pub(crate) async fn find_closed(&self) -> Result<Vec<String>, JobError> {
        let statement = "SELECT id FROM jobs WHERE project_id IS NULL AND sealed_key IS NOT NULL \
             AND (sealed_key <> '' OR data NOT IN ('none', 'missing')) ORDER BY id";
        Ok(sqlx::query_scalar(statement)
            .fetch_all(self.db.pool())
            .await?)
    }

    /// Drops what is in a job, with its keys. The reason of one that was encrypted stays, as it quotes nothing.
    pub(crate) async fn empty(&self, id: &str) -> Result<(), JobError> {
        sqlx::query(
            "UPDATE jobs SET sealed_key = '', token_key = '', sealed_runner = NULL, given_to = NULL, sealed_reason = NULL, \
             reason = CASE WHEN sealed_key IS NULL THEN NULL ELSE reason END, \
             circuit_name = NULL, result = NULL, kept_bytes = 0, data = CASE WHEN data = 'none' THEN 'none' ELSE 'missing' END \
             WHERE id = $1",
        )
        .bind(id)
        .execute(self.db.pool())
        .await?;
        Ok(())
    }

    /// Notes where the file of what a job measured is, and how many bytes of it are here.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn set_data(&self, id: &str, data: Data, bytes: usize) -> Result<(), JobError> {
        sqlx::query("UPDATE jobs SET data = $1, kept_bytes = kept_bytes + $2 WHERE id = $3")
            .bind(data.name())
            .bind(to_bigint(bytes))
            .bind(id)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// Deletes a job.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn delete(&self, id: &str) -> Result<(), JobError> {
        sqlx::query("DELETE FROM jobs WHERE id = $1")
            .bind(id)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// The jobs that a device has not said it has, though they were sent to it, the oldest first.
    pub(crate) async fn find_sent(&self, device: &str) -> Result<Vec<String>, JobError> {
        self.find_ids(device, "delivery = 'sent'", true, Utc::now())
            .await
    }

    /// The jobs that a device has measured, whose data it still has, the oldest first.
    pub(crate) async fn find_remote(&self, device: &str) -> Result<Vec<String>, JobError> {
        self.find_ids(device, "data = 'remote'", false, Utc::now())
            .await
    }

    /// The jobs that a device has, and has said nothing of since a time.
    pub(crate) async fn find_silent(
        &self,
        device: &str,
        since: DateTime<Utc>,
    ) -> Result<Vec<String>, JobError> {
        self.find_ids(device, "delivery = 'delivered'", true, since)
            .await
    }

    /// The ids of the jobs of a device that meet a condition and have not changed since a time, the oldest first.
    async fn find_ids(
        &self,
        device: &str,
        condition: &'static str,
        is_open: bool,
        updated_before: DateTime<Utc>,
    ) -> Result<Vec<String>, JobError> {
        let open = if is_open { HAS_NOT_ENDED } else { "1 = 1" };
        let statement = format!(
            "SELECT id FROM jobs WHERE device = $1 AND updated_at <= $2 AND {condition} AND {open} ORDER BY created_at, id"
        );
        let ids = sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
            .bind(device)
            .bind(to_millis(updated_before))
            .fetch_all(self.db.pool())
            .await?;
        Ok(ids)
    }

    /// The jobs that ended, and have not changed since a time.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_ended(&self, before: DateTime<Utc>) -> Result<Vec<String>, JobError> {
        let statement = format!(
            "SELECT id FROM jobs WHERE updated_at < $1 AND NOT ({HAS_NOT_ENDED}) ORDER BY updated_at, id"
        );
        Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
            .bind(to_millis(before))
            .fetch_all(self.db.pool())
            .await?)
    }

    /// The jobs of a user.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_of_user(&self, user_id: &str) -> Result<Vec<String>, JobError> {
        let statement = "SELECT id FROM jobs WHERE user_id = $1 ORDER BY created_at, id";
        Ok(sqlx::query_scalar(statement)
            .bind(user_id)
            .fetch_all(self.db.pool())
            .await?)
    }

    /// Deletes the jobs whose circuits have not come for this long, and gives their ids.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn delete_awaited(&self, age: TimeDelta) -> Result<Vec<String>, JobError> {
        let statement =
            "DELETE FROM jobs WHERE delivery = 'awaited' AND created_at <= $1 RETURNING id";
        Ok(sqlx::query_scalar(statement)
            .bind(to_millis(Utc::now() - age))
            .fetch_all(self.db.pool())
            .await?)
    }

    /// Fails the jobs that were sent to their device this long ago, if it is still not known whether it got them. What a
    /// device tells of one later still takes its time.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn give_up_on_sent(&self, age: TimeDelta) -> Result<(), JobError> {
        let now = Utc::now();
        let statement = format!(
            "UPDATE jobs SET status = 'failed', reason = $1, updated_at = $2 \
             WHERE delivery = 'sent' AND updated_at <= $3 AND {HAS_NOT_ENDED} RETURNING id, user_id"
        );
        let failed = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind("whether the device got it is not known")
            .bind(to_millis(now))
            .bind(to_millis(now - age))
            .fetch_all(self.db.pool())
            .await?;
        for row in failed {
            self.tell_of(row.try_get("id")?, row.try_get("user_id")?);
        }
        Ok(())
    }
}

/// A job from its row.
fn read_job(row: &AnyRow) -> Result<Job, JobError> {
    let status: String = row.try_get("status")?;
    let delivery: String = row.try_get("delivery")?;
    let data: String = row.try_get("data")?;
    let timestamps: Option<String> = row.try_get("timestamps")?;
    let mut result: Option<String> = row.try_get("result")?;
    let mut circuit_name: Option<String> = row.try_get("circuit_name")?;
    let seal = match row.try_get::<Option<String>, _>("sealed_key")? {
        Some(by_project) => Some(JobSeal {
            by_project,
            by_token: read_text(row, "token_key")?,
            runner: read_text(row, "sealed_runner")?,
            given_to: row.try_get("given_to")?,
            circuit_name: circuit_name.take(),
            reason: row.try_get("sealed_reason")?,
            result: result.take(),
        }),
        None => None,
    };
    Ok(Job {
        id: row.try_get("id")?,
        device: row.try_get("device")?,
        twin_of: row.try_get("twin_of")?,
        project_id: row.try_get("project_id")?,
        user_id: row.try_get("user_id")?,
        calibration_date: row.try_get("calibration_date")?,
        is_pulse_allowed: row.try_get::<i64, _>("is_pulse_allowed")? != 0,
        shape: JobShape {
            circuit_name,
            circuit_count: row.try_get("circuit_count")?,
            shots: row.try_get("shots")?,
            meas_level: row.try_get("meas_level")?,
            meas_return: row.try_get("meas_return")?,
        },
        source: read_source(row)?,
        status: JobStatus::from_name(&status).ok_or_else(|| spoiled("status"))?,
        reason: row.try_get("reason")?,
        result: result
            .map(serde_json::value::RawValue::from_string)
            .transpose()
            .map_err(|_| spoiled("result"))?,
        timestamps: timestamps
            .map(|text| serde_json::from_str(&text))
            .transpose()
            .map_err(|_| spoiled("timestamps"))?,
        qpu_seconds: row.try_get::<Option<i64>, _>("qpu_us")?.map(to_seconds),
        delivery: Delivery::from_name(&delivery).ok_or_else(|| spoiled("delivery"))?,
        data: Data::from_name(&data).ok_or_else(|| spoiled("data"))?,
        created_at: from_millis(row.try_get("created_at")?),
        updated_at: from_millis(row.try_get("updated_at")?),
        seal,
    })
}

/// A text of a row, which is empty if there is none.
fn read_text(row: &AnyRow, column: &str) -> Result<String, sqlx::Error> {
    Ok(row
        .try_get::<Option<String>, _>(column)?
        .unwrap_or_default())
}

/// Makes the key of a new job, encrypted for those who may open it. None if its project is not encrypted.
fn make_seal(new: &NewJob<'_>, id: &str, token: &str) -> Result<Option<JobSeal>, JobError> {
    let key = JobKey::generate(id);
    let Some(by_project) = new.project.seal_job_key(&key) else {
        return Ok(None);
    };
    let runner = new.runner.ok_or_else(|| refuse_encrypted(new.device))?;
    Ok(Some(JobSeal {
        by_project,
        by_token: key.seal_with_token(token),
        runner: key.seal_text(JobPart::Runner, &runner.fingerprint),
        ..JobSeal::default()
    }))
}

/// The error of a device whose runner has told no key for jobs, as those before 2027.2.
pub(super) fn refuse_encrypted(device: &str) -> JobError {
    JobError::Conflict(format!(
        "{device} takes no job of an encrypted project: its runner is older than 2027.2, or was not started with qrace-runner start"
    ))
}

/// The file that a job ran from its row, unless it or its version is gone.
fn read_source(row: &AnyRow) -> Result<Option<JobSource>, JobError> {
    let file_id: Option<String> = row.try_get("file_id")?;
    let version_id: Option<String> = row.try_get("file_version_id")?;
    Ok(file_id
        .zip(version_id)
        .map(|(file_id, version_id)| JobSource {
            file_id,
            version_id,
        }))
}

/// Refuses a project whose files here have more than `max_bytes`.
async fn check_room(
    connection: &mut AnyConnection,
    project_id: &str,
    max_bytes: i64,
) -> Result<(), JobError> {
    let kept: i64 = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(kept_bytes), 0) AS BIGINT) FROM jobs WHERE project_id = $1",
    )
    .bind(project_id)
    .fetch_one(connection)
    .await?;
    if kept > max_bytes {
        let message = "the files of the project's jobs have as many bytes as they may: delete jobs that are done with";
        return Err(JobError::Conflict(message.to_owned()));
    }
    Ok(())
}

/// The seconds since a time in which a device has run no job, as far as is known.
async fn get_time_left(
    connection: &mut AnyConnection,
    device: &str,
    since: i64,
) -> Result<f64, JobError> {
    let charged: i64 = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(qpu_us), 0) AS BIGINT) FROM jobs WHERE device = $1 AND charged_at >= $2",
    )
    .bind(device)
    .bind(since)
    .fetch_one(connection)
    .await?;
    let age = Utc::now() - from_millis(since);
    Ok((age.as_seconds_f64() - to_seconds(charged)).max(0.0))
}

/// A length as the database has it.
fn to_bigint(bytes: usize) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

/// A text as PostgreSQL keeps it: every character but one.
fn drop_nul(text: &str) -> String {
    text.replace('\0', "")
}

/// The error of a column with something that this program did not write.
fn spoiled(column: &str) -> JobError {
    sqlx::Error::ColumnDecode {
        index: column.to_owned(),
        source: "it is nothing that a cloud writes".into(),
    }
    .into()
}

/// Whole microseconds, as the database has them.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a number that is too large becomes the largest"
)]
fn to_microseconds(seconds: f64) -> i64 {
    (seconds * MICROSECONDS).round() as i64
}

/// Seconds, as the API has them.
#[expect(
    clippy::cast_precision_loss,
    reason = "no job runs so long that a microsecond is lost"
)]
pub(crate) fn to_seconds(microseconds: i64) -> f64 {
    microseconds as f64 / MICROSECONDS
}
