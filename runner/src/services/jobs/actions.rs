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

//! What a user does to a job through the API: submits, cancels and deletes it

use std::path::PathBuf;

use chrono::{DateTime, Utc};

use crate::libs::cloud::CloudClient;
use crate::libs::config::DeviceSettings;
use crate::libs::config::datetime::utc_now_str;
use crate::libs::config::folders::{delete_job_files, wake_workers};
use crate::libs::db::Db;
use crate::services::devices::parameters;
use crate::services::jobs::{
    Job, JobError, JobStatus, JobsStore, Queuing, Reason, SealedKey, Stage, updates,
};

/// A job file uploaded to the device
// it borrows the request's bytes rather than copying a file that may be large, hence `'u`
pub struct Upload<'u> {
    pub job_id: String,
    pub user_id: String,
    pub content: &'u [u8],
    /// the key of a job of an encrypted project, whose content is encrypted with it
    pub key: Option<SealedKey>,
    /// the seconds it is likely to run, as far as that is known before its circuits are compiled
    pub estimated_duration: f64,
    /// the project that it is for, if the cloud says so
    pub project_id: Option<String>,
    /// whether a booker's job waits for the time outside bookings
    pub is_booking_excluded: bool,
}

/// Refuses a job whose id is taken
pub async fn check_new(jobs: &JobsStore, job_id: &str) -> Result<(), JobError> {
    if jobs.is_stored(job_id).await? {
        return Err(JobError::Exists(job_id.to_owned()));
    }
    Ok(())
}

/// Keeps the job's file and queues the job for preprocessing, waking the device's heavy
/// worker
pub async fn enqueue(
    jobs: &JobsStore,
    db: &Db,
    settings: &DeviceSettings,
    backend_name: &str,
    upload: Upload<'_>,
) -> Result<Job, JobError> {
    let job_file = settings.job_upload_pool().join(&upload.job_id);
    let content = upload.content;
    let now = utc_now_str();
    let calibration_date = parameters::calibration(db, backend_name)
        .await?
        .last_calibrated;
    let queuing = Queuing {
        project_id: upload.project_id.clone(),
        is_booking_excluded: upload.is_booking_excluded,
        key: upload.key.clone(),
    };
    let job = get_queued_job(upload, backend_name, calibration_date, now);
    let received_file = keep_received(settings, content).await?;
    let place_file = || std::fs::rename(&received_file, &job_file);
    let inserted = jobs.insert_with_file(&job, &queuing, place_file).await;
    if inserted.is_err() {
        // another upload took the id meanwhile
        let _ = tokio::fs::remove_file(&received_file).await;
    }
    inserted?;
    wake_workers(settings, "heavy");
    Ok(job)
}

/// Cancels the job for the reason, and tells the cloud, as a job cancelled with its job token, not
/// through the cloud, is news to the cloud
pub async fn cancel(
    jobs: &JobsStore,
    db: &Db,
    cloud: Option<&CloudClient>,
    job_id: &str,
    reason: impl Into<Reason>,
) -> Result<(), JobError> {
    let reason = reason.into();
    let job = jobs
        .mark_ended(job_id, |job| mark_cancelled(job, reason))
        .await?;
    updates::send(db, cloud, &job).await?;
    Ok(())
}

/// Cancels the user's jobs that have not ended, and removes the user from their jobs
pub async fn forget_user(jobs: &JobsStore, user_id: &str) -> Result<(), JobError> {
    for job in jobs.find(Some(user_id), None, 0, None).await? {
        if job.status.is_terminal() {
            continue;
        }
        let reason = Reason::from("Cancelled on user deletion");
        let cancelled = jobs
            .mark_ended(&job.job_id, |job| mark_cancelled(job, reason))
            .await;
        match cancelled {
            // it may end after it was found
            Ok(_) | Err(JobError::AlreadyEnded(..)) => {}
            Err(error) => return Err(error),
        }
    }
    jobs.clear_user(user_id).await?;
    Ok(())
}

/// Deletes the job and its files, having cancelled it unless it had ended. One that the device runs now is refused, even if
/// it is cancelled, as the time that it takes is told only once it has run
pub async fn delete(
    jobs: &JobsStore,
    db: &Db,
    cloud: Option<&CloudClient>,
    settings: &DeviceSettings,
    job: &Job,
) -> Result<(), JobError> {
    let job_id = job.job_id.as_str();
    if is_executing(settings, job) {
        return Err(JobError::Executing(job_id.to_owned()));
    }
    if !job.status.is_terminal() {
        match cancel(jobs, db, cloud, job_id, "Cancelled by a user").await {
            // it may end after it was found
            Err(JobError::AlreadyEnded(..)) => {}
            result => result?,
        }
    }
    let experiment_folder = jobs.delete(job_id).await?;
    delete_job_files(settings, job_id, experiment_folder.as_deref())?;
    Ok(())
}

/// Whether the device runs the job now, so far as one can tell: its worker may have died
fn is_executing(settings: &DeviceSettings, job: &Job) -> bool {
    let started = job
        .timestamps
        .as_ref()
        .and_then(|timestamps| timestamps.execution.as_ref()?.started.as_deref());
    let limit = settings.max_execution_time;
    job.stage == Stage::ExecW
        && started
            .and_then(|started| started.parse::<DateTime<Utc>>().ok())
            .is_some_and(|started| limit <= 0 || (Utc::now() - started).num_seconds() < limit)
}

/// Writes what was uploaded to a file of its own in the upload pool, so that uploads of the same
/// job cannot write over each other
async fn keep_received(settings: &DeviceSettings, content: &[u8]) -> std::io::Result<PathBuf> {
    let pool = settings.job_upload_pool();
    tokio::fs::create_dir_all(&pool).await?;
    let file = pool.join(format!(".received-{}", uuid::Uuid::new_v4()));
    tokio::fs::write(&file, content).await?;
    Ok(file)
}

/// The job of an upload, waiting to be preprocessed
fn get_queued_job(
    upload: Upload<'_>,
    backend_name: &str,
    calibration_date: String,
    created_at: String,
) -> Job {
    Job {
        job_id: upload.job_id,
        device: backend_name.to_owned(),
        calibration_date,
        user_id: Some(upload.user_id),
        estimated_duration: Some(upload.estimated_duration),
        timestamps: None,
        stage: Stage::PreProcQ,
        status: JobStatus::Pending,
        failure_reason: None,
        cancellation_reason: None,
        download_url: None,
        result: None,
        sealed_result: None,
        sealed_reason: None,
        created_at: Some(created_at.clone()),
        updated_at: Some(created_at),
    }
}

/// Ends the job as cancelled for the reason
fn mark_cancelled(job: &mut Job, reason: Reason) {
    job.status = JobStatus::Cancelled;
    match reason {
        Reason::Plain(reason) => job.cancellation_reason = Some(reason),
        Reason::Sealed(reason) => job.sealed_reason = Some(reason),
    }
    job.updated_at = Some(utc_now_str());
}
