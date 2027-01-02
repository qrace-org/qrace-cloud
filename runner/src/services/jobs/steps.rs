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

//! The steps a worker takes a job through: claiming the next job waiting for a stage, running
//! the stage's task within its time limit, and moving the job on

use chrono::Utc;

use crate::libs::circuits::CircuitPool;
use crate::libs::config::folders::wake_workers;
use crate::libs::crypto::{JobKey, NotOpened};
use crate::libs::scheduler::Limits;
use crate::services::bookings;
use crate::services::devices::DeviceResources;
use crate::services::jobs::stages::{mark_job_failed, update_job_stage};
use crate::services::jobs::tasks::{self, TaskError};
use crate::services::jobs::{
    ClaimedJob, ExecutionClaim, Job, JobError, JobStatus, Stage, queue, store_of, updates, upkeep,
};

/// Preprocesses the device's oldest job waiting for it; whether there was one
pub async fn preprocess_next(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
) -> Result<bool, JobError> {
    let Some(claimed) = claim_oldest(device, Stage::PreProcQ).await? else {
        return Ok(false);
    };
    let outcome = preprocess_claimed(device, pool, limits, &claimed).await;
    ignore_deletion(&claimed.job.job_id, outcome)?;
    Ok(true)
}

/// Executes the job the bookings let run next on the device; whether there was one
pub async fn execute_next(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
) -> Result<bool, JobError> {
    let claim = ExecutionClaim {
        runner: device.public_key(),
        now: Utc::now(),
        max_idle: upkeep::get_max_idle_time(&device.settings),
    };
    let claimed = queue::claim_next_execution(&device.db, device.name(), claim).await?;
    let Some(claimed) = claimed else {
        return Ok(false);
    };
    let outcome = execute_claimed(device, pool, limits, &claimed).await;
    ignore_deletion(&claimed.job.job_id, outcome)?;
    Ok(true)
}

/// Postprocesses the device's oldest executed job; whether there was one
pub async fn postprocess_next(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
) -> Result<bool, JobError> {
    let Some(claimed) = claim_oldest(device, Stage::PstProcQ).await? else {
        return Ok(false);
    };
    let outcome = postprocess_claimed(device, pool, limits, &claimed).await;
    ignore_deletion(&claimed.job.job_id, outcome)?;
    Ok(true)
}

/// Leaves quietly a job found deleted, as a user may delete one at any stage
pub(crate) fn ignore_deletion(
    job_id: &str,
    outcome: Result<(), TaskError>,
) -> Result<(), JobError> {
    match outcome {
        Ok(()) => Ok(()),
        Err(TaskError::Deleted(_)) => {
            tracing::info!("job {job_id} was deleted while a worker had it");
            Ok(())
        }
        Err(TaskError::Db(error)) => Err(error.into()),
        Err(TaskError::Job(error)) => Err(error),
        Err(error) => {
            tracing::error!("job {job_id}: {error}");
            Ok(())
        }
    }
}

/// Marks the job failed, and tells the cloud, unless it has ended
pub(crate) async fn fail_job(
    device: &DeviceResources,
    job_id: &str,
    reason: &str,
) -> Result<(), JobError> {
    if let Some(job) = mark_job_failed(device, job_id, reason).await? {
        updates::send(&device.db, device.cloud.as_deref(), &job).await?;
    }
    Ok(())
}

/// Claims the device's oldest job that waits at the queue's stage and that this runner can open
async fn claim_oldest(
    device: &DeviceResources,
    queue: Stage,
) -> Result<Option<ClaimedJob>, JobError> {
    let (name, runner) = (device.name(), device.public_key());
    Ok(queue::claim_oldest(&device.db, name, queue, runner, Utc::now()).await?)
}

/// The key of a claimed job, if it is of an encrypted project
fn open_key(device: &DeviceResources, claimed: &ClaimedJob) -> Result<Option<JobKey>, NotOpened> {
    let Some(sealed) = &claimed.sealed_key else {
        return Ok(None);
    };
    let pair = device.job_keys.as_ref().ok_or(NotOpened)?;
    JobKey::open(pair, &claimed.job.job_id, sealed).map(Some)
}

/// Fails a claimed job whose key does not open
async fn fail_locked(device: &DeviceResources, job: &Job) -> Result<(), TaskError> {
    Ok(fail_job(device, &job.job_id, "its key cannot be decrypted").await?)
}

/// Preprocesses the claimed job, and moves it on or fails it
async fn preprocess_claimed(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
    claimed: &ClaimedJob,
) -> Result<(), TaskError> {
    let job = &claimed.job;
    let Ok(key) = open_key(device, claimed) else {
        return fail_locked(device, job).await;
    };
    let job_file = device.settings.job_upload_pool().join(&job.job_id);
    let limit = device.settings.max_preprocessing_time;
    let task = tasks::preprocess(device, pool, job, key.as_ref(), &job_file);
    match run_within_limit(device, pool, limits, limit, task).await {
        Some(Ok(preprocessed)) => mark_preprocessed(device, &preprocessed)
            .await
            .map_err(TaskError::from),
        Some(Err(error)) => {
            log_failure("preprocess", job, key.as_ref(), &error);
            Ok(())
        }
        None => fail_job(device, &job.job_id, "timed out")
            .await
            .map_err(TaskError::from),
    }
}

/// Runs the task within the limit, allowing past it the cloud's response timeout, for telling the cloud
/// of the step; none if it ran out of time
// generic over the task's result: `impl Future` is any `async` call not yet awaited
async fn run_within_limit<T>(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
    seconds: i64,
    task: impl Future<Output = T>,
) -> Option<T> {
    let extra = device.settings.cloud_response_timeout;
    limits.run(seconds, extra, task, || pool.until_free()).await
}

/// Leaves the preprocessed job for the bookings to let execute, or fails a booker's that is
/// too long for what is left of their booking
async fn mark_preprocessed(device: &DeviceResources, job: &Job) -> Result<(), JobError> {
    let now = Utc::now();
    let booking = bookings::active(&device.db, device.name(), now).await?;
    if let Some(booking) = booking {
        let left = (booking.end_utc - now).num_microseconds().unwrap_or(0) as f64 / 1e6;
        if booking.user_id == job.user_id
            && !queue::is_booking_excluded(&device.db, device.name(), &job.job_id).await?
            && job.estimated_duration.unwrap_or(0.0) > left
        {
            let reason = "job too long for the time left in the booking";
            return fail_job(device, &job.job_id, reason).await;
        }
    }
    update_job_stage(&store_of(device), &job.job_id, Stage::ExecQ).await?;
    Ok(())
}

/// Logs why a stage's task did not finish, but not what may quote the circuits of a job that has a key
fn log_failure(task: &str, job: &Job, key: Option<&JobKey>, error: &TaskError) {
    match error {
        TaskError::Deleted(job_id) => {
            tracing::info!("job {job_id} was deleted while a worker had it");
        }
        _ if key.is_some() => tracing::error!("{task} of job {} failed", job.job_id),
        error => tracing::error!("{task} failed: {}", error.repr()),
    }
}

/// Executes the claimed job, and moves it on or fails it
async fn execute_claimed(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
    claimed: &ClaimedJob,
) -> Result<(), TaskError> {
    let job = &claimed.job;
    let Ok(key) = open_key(device, claimed) else {
        return fail_locked(device, job).await;
    };
    let limit = device.settings.max_execution_time;
    let task = tasks::execute(device, pool, job, key.as_ref());
    match run_within_limit(device, pool, limits, limit, task).await {
        Some(Ok(results_file)) => mark_executed(device, &job.job_id, &results_file).await,
        Some(Err(error)) => {
            log_failure("execute", job, key.as_ref(), &error);
            Ok(())
        }
        None => fail_job(device, &job.job_id, "timed out")
            .await
            .map_err(TaskError::from),
    }
}

/// Leaves the executed job for a light worker to postprocess its results file
async fn mark_executed(
    device: &DeviceResources,
    job_id: &str,
    results_file: &std::path::Path,
) -> Result<(), TaskError> {
    // before the stage, which lets a light worker claim the job and read its results file
    let found = queue::set_executed(
        &device.db,
        device.name(),
        job_id,
        Utc::now(),
        &results_file.display().to_string(),
    )
    .await?;
    if !found {
        return Err(TaskError::Deleted(job_id.to_owned()));
    }
    update_job_stage(&store_of(device), job_id, Stage::PstProcQ).await?;
    wake_workers(&device.settings, "light");
    Ok(())
}

/// Postprocesses the claimed job, and moves it on or fails it
async fn postprocess_claimed(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
    claimed: &ClaimedJob,
) -> Result<(), TaskError> {
    let job = &claimed.job;
    let Ok(key) = open_key(device, claimed) else {
        return fail_locked(device, job).await;
    };
    let results_file = claimed.results_file.as_deref().unwrap_or_default();
    let limit = device.settings.max_postprocessing_time;
    let task = tasks::postprocess(device, pool, job, key.as_ref(), results_file.as_ref());
    let outcome = run_within_limit(device, pool, limits, limit, task)
        .await
        .unwrap_or_else(|| Err(TaskError::Other(describe_overrun(limit))));
    match outcome {
        Ok(()) => mark_postprocessed(device, &job.job_id).await,
        // the job was deleted
        Err(error @ TaskError::Deleted(_)) => Err(error),
        Err(error) => {
            match key {
                Some(_) => tracing::error!("postprocess of job {} failed", job.job_id),
                None => tracing::error!("{error}"),
            }
            fail_job(device, &job.job_id, "error during post processing")
                .await
                .map_err(TaskError::from)
        }
    }
}

/// Why a step that ran out of time failed
fn describe_overrun(seconds: i64) -> String {
    format!("took longer than {seconds} seconds")
}

/// Moves the postprocessed job to its final stage, and tells the cloud
async fn mark_postprocessed(device: &DeviceResources, job_id: &str) -> Result<(), TaskError> {
    let mut job = update_job_stage(&store_of(device), job_id, Stage::FinalQ).await?;
    if job.status == JobStatus::Successful {
        // "It is finished." (John 19:30)
        job = update_job_stage(&store_of(device), job_id, Stage::FinalW).await?;
    }
    updates::send(&device.db, device.cloud.as_deref(), &job).await?;
    Ok(())
}
