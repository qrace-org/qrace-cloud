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

//! The jobs of a project whose owner has it encrypted, or not any more.
//!
//! Each job has a key of its own, so that they are written anew one after the other while the project is used. What is noted in
//! `ClearCopies` says which are still to be done, also after the cloud has stopped in between.

use sqlx::{AnyConnection, Row};
use tokio::sync::OwnedMutexGuard;

use super::courier::{Courier, lock, may_arrive};
use super::error::JobError;
use super::job::{Data, Delivery, Job};
use super::store::{HAS_NOT_ENDED, Jobs};
use crate::libs::crypto::{JobKey, JobPart};
use crate::services::accounts::{Conversion, OpenProject, note_clear_copy};
use crate::services::devices::{Asker, DeviceError, Request};

impl Jobs {
    /// Refuses to change how a project is stored while its jobs are under way. None begins until the transaction has ended if that
    /// keeps the row of the project.
    ///
    /// # Errors
    ///
    /// Fails then, or if the database does.
    pub async fn check_all_kept(
        &self,
        connection: &mut AnyConnection,
        project_id: &str,
    ) -> Result<(), JobError> {
        let count = |condition: &str| {
            format!("SELECT COUNT(*) FROM jobs WHERE project_id = $1 AND {condition}")
        };
        for (condition, message) in [
            (
                HAS_NOT_ENDED,
                "a job of the project waits or runs: wait for it, or cancel it",
            ),
            (
                "data = 'remote'",
                "a device still has what a job of the project measured: wait until the cloud has fetched it",
            ),
        ] {
            let found: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(count(condition)))
                .bind(project_id)
                .fetch_one(&mut *connection)
                .await?;
            if found != 0 {
                return Err(JobError::Conflict(message.to_owned()));
            }
        }
        Ok(())
    }

    /// Notes which jobs of a project that is encrypted from now on are in the clear, here and at their devices.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn note_clear_copies(&self, conversion: &mut Conversion) -> Result<(), JobError> {
        let project_id = conversion.after.id();
        let connection = &mut *conversion.transaction;
        let statement = "SELECT id, CASE WHEN delivery IN ('sent', 'delivered') THEN device END AS place FROM jobs \
             WHERE project_id = $1 AND sealed_key IS NULL";
        let rows = sqlx::query(statement)
            .bind(project_id)
            .fetch_all(&mut *connection)
            .await?;
        for row in &rows {
            let (id, place): (String, Option<String>) = (row.try_get("id")?, row.try_get("place")?);
            note_clear_copy(connection, project_id, &id, place.as_deref()).await?;
        }
        Ok(())
    }

    /// Lists the encrypted jobs of a project.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_encrypted(
        &self,
        connection: &mut AnyConnection,
        project_id: &str,
    ) -> Result<Vec<String>, JobError> {
        let statement = "SELECT id FROM jobs WHERE project_id = $1 AND sealed_key IS NOT NULL ORDER BY created_at, id";
        Ok(sqlx::query_scalar(statement)
            .bind(project_id)
            .fetch_all(connection)
            .await?)
    }

    /// Writes a job encrypted whose files are so already, and have so many bytes. Its own token opens it no longer, as the cloud does
    /// not know that.
    async fn encrypt(
        &self,
        job: &Job,
        project: &OpenProject,
        key: &JobKey,
        bytes: u64,
    ) -> Result<(), JobError> {
        let seal = |part, text: Option<&str>| text.map(|text| key.seal_text(part, text));
        let mut transaction = self.db().begin().await?;
        // Changes nothing, but whoever changes the keys of the project waits until this is done.
        sqlx::query("UPDATE projects SET is_active = is_active WHERE id = $1")
            .bind(project.id())
            .execute(&mut *transaction)
            .await?;
        project.check_current(&mut transaction).await?;
        sqlx::query(
            "UPDATE jobs SET sealed_key = $1, token_key = '', circuit_name = $2, result = $3, sealed_reason = $4, reason = NULL, \
             kept_bytes = $5 WHERE id = $6",
        )
        .bind(project.seal_job_key(key))
        .bind(seal(JobPart::CircuitName, job.shape.circuit_name.as_deref()))
        .bind(seal(JobPart::Result, job.result.as_deref().map(|result| result.get())))
        .bind(seal(JobPart::Reason, job.reason.as_deref()))
        .bind(i64::try_from(bytes).unwrap_or(i64::MAX))
        .bind(&job.id)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Writes a job in the clear that has been opened, and whose files are so already, and have so many bytes.
    async fn decrypt(&self, job: &Job, bytes: u64) -> Result<(), JobError> {
        sqlx::query(
            "UPDATE jobs SET sealed_key = NULL, token_key = NULL, sealed_runner = NULL, given_to = NULL, sealed_reason = NULL, \
             circuit_name = $1, result = $2, reason = $3, kept_bytes = $4 WHERE id = $5",
        )
        .bind(job.shape.circuit_name.as_deref())
        .bind(job.result.as_deref().map(|result| result.get()))
        .bind(job.reason.as_deref())
        .bind(i64::try_from(bytes).unwrap_or(i64::MAX))
        .bind(&job.id)
        .execute(self.db().pool())
        .await?;
        Ok(())
    }
}

impl Courier {
    /// Waits until nobody else writes the jobs of a project anew, and has others wait until what this gives is dropped.
    pub async fn take_conversion_turn(&self, project_id: &str) -> OwnedMutexGuard<()> {
        let turn = {
            let mut conversions = lock(&self.conversions);
            conversions
                .entry(project_id.to_owned())
                .or_default()
                .clone()
        };
        turn.lock_owned().await
    }

    /// Writes the encrypted jobs of a project in the clear, in the turn of [`Courier::take_conversion_turn`]. Should the project stay
    /// encrypted, they are encrypted again once somebody opens it.
    ///
    /// # Errors
    ///
    /// Fails if a job does not open, or if a file cannot be written.
    pub async fn decrypt_jobs(&self, project: &OpenProject) -> Result<(), JobError> {
        let mut connection = self.jobs.db().pool().acquire().await?;
        let ids = self
            .jobs
            .list_encrypted(&mut connection, project.id())
            .await?;
        drop(connection);
        for id in ids {
            self.decrypt_job(&id, project).await?;
        }
        Ok(())
    }

    /// Encrypts the jobs of an encrypted project that are in the clear here, and has the devices that are online delete what they have of
    /// these.
    pub(super) async fn encrypt_jobs(&self, project: &OpenProject) -> Result<(), JobError> {
        let _turn = self.take_conversion_turn(project.id()).await;
        for id in self.copies.list_here(project.id()).await? {
            self.encrypt_job(&id, project).await?;
        }
        for device in self.copies.list_devices(project.id()).await? {
            if self.links.is_open(&device)
                && let Err(error) = self.delete_clear_copies(&device).await
            {
                tracing::warn!("{device} still has jobs of an encrypted project: {error}");
            }
        }
        Ok(())
    }

    /// Has a device delete the jobs that it has from before their projects were encrypted.
    pub(super) async fn delete_clear_copies(&self, device: &str) -> Result<(), JobError> {
        for job_id in self.copies.list_at(device).await? {
            self.delete_clear_copy(device, &job_id).await?;
        }
        Ok(())
    }

    /// Drops what is in the clear here of jobs whose project was deleted before they were encrypted.
    pub(super) async fn empty_clear(&self) -> Result<(), JobError> {
        for job_id in self.copies.list_closed().await? {
            self.empty_job(&job_id).await?;
            self.copies.forget(&job_id, None).await?;
        }
        Ok(())
    }

    async fn encrypt_job(&self, id: &str, project: &OpenProject) -> Result<(), JobError> {
        let _download = self.stop_download(id).await;
        let job = match self.jobs.get(id).await {
            Err(JobError::NotFound(_)) => return Ok(self.copies.forget(id, None).await?),
            job => job?,
        };
        if !job.is_encrypted() {
            let key = JobKey::generate(id);
            let bytes = self.files.encrypt(id, &key).await?;
            self.jobs.encrypt(&job, project, &key, bytes).await?;
        }
        // Only now, as until then they are all that there is.
        self.files.remove_form(id, false).await?;
        Ok(self.copies.forget(id, None).await?)
    }

    async fn decrypt_job(&self, id: &str, project: &OpenProject) -> Result<(), JobError> {
        let _download = self.stop_download(id).await;
        let mut job = match self.jobs.get(id).await {
            Err(JobError::NotFound(_)) => return Ok(()),
            job => job?,
        };
        let Some(key) = job.open_key(project)? else {
            return Ok(());
        };
        job.open(&key)?;
        if !job.status.has_ended() || job.data == Data::Remote {
            let message = "the project has got a job meanwhile: try again once that has ended";
            return Err(JobError::Conflict(message.to_owned()));
        }
        // Before anything is written in the clear, so that it does not stay so unnoticed.
        self.copies.note_here(project.id(), id).await?;
        let bytes = self.files.decrypt(id, &key).await?;
        self.jobs.decrypt(&job, bytes).await?;
        self.files.remove_form(id, true).await
    }

    async fn delete_clear_copy(&self, device: &str, job_id: &str) -> Result<(), JobError> {
        let _turn = self.take_turn(device).await;
        match self.jobs.get(job_id).await {
            // The next round finds it there, or not.
            Ok(job) if job.delivery == Delivery::Sent && may_arrive(&job) => return Ok(()),
            Ok(_) | Err(JobError::NotFound(_)) => {}
            Err(error) => return Err(error),
        }
        let asker = Asker {
            is_admin: true,
            ..Asker::default()
        };
        let request = Request::new("DELETE", format!("/jobs/{job_id}"));
        let answer = self.links.ask(device, &asker, request).await?;
        match answer.read_success().await {
            Ok(_) | Err(DeviceError::Refused { status: 404, .. }) => {
                Ok(self.copies.forget(job_id, Some(device)).await?)
            }
            // It may delete the next one all the same.
            Err(error @ DeviceError::Refused { .. }) => {
                tracing::warn!("{device} has not deleted the job {job_id} yet: {error}");
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }
}
