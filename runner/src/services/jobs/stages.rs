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

//! A job's way through the stages: the status and timestamps each sets, and its failure

use crate::libs::config::DeviceSettings;
use crate::libs::config::datetime::utc_now_str;
use crate::services::devices::DeviceResources;
use crate::services::jobs::{
    Job, JobError, JobLog, JobStatus, JobsStore, Reason, Stage, TimestampPair, Timestamps, store_of,
};

/// The name of the stage in the job supervisor log
pub fn verbose_name(stage: Stage) -> &'static str {
    match stage {
        Stage::RegQ => "registration queue",
        Stage::RegW => "registration worker",
        Stage::PreProcQ => "pre-processing queue",
        Stage::PreProcW => "pre-processing worker",
        Stage::ExecQ => "execution queue",
        Stage::ExecW => "execution worker",
        Stage::PstProcQ => "post-processing queue",
        Stage::PstProcW => "post-processing worker",
        Stage::FinalQ => "finalization queue",
        Stage::FinalW => "finalization worker",
    }
}

/// Moves the job to the stage, with its timestamps and, unless it has ended, its status
pub async fn update_job_stage(
    jobs: &JobsStore,
    job_id: &str,
    stage: Stage,
) -> Result<Job, JobError> {
    let job = jobs.get_one(job_id).await?;
    let now = utc_now_str();
    let timestamps = get_timestamps(&job, stage, &now);
    jobs.update(job_id, |job| {
        job.status = get_status_of(stage);
        job.stage = stage;
        job.timestamps = Some(timestamps);
        job.updated_at = Some(now);
    })
    .await
}

/// Writes the error to the device's job supervisor log
pub fn log_job_error(settings: &DeviceSettings, message: &str) {
    let log = JobLog::new(
        settings.job_supervisor_log(),
        settings.job_supervisor_log_max_bytes,
        settings.job_supervisor_log_backup_count,
    );
    if let Err(error) = log.error(message) {
        tracing::warn!("{}: {error}", settings.job_supervisor_log().display());
    }
}

/// Marks the job failed for the reason, and logs it, unless it has already ended. The log does not say
/// what a reason is that is encrypted
pub async fn mark_job_failed(
    device: &DeviceResources,
    job_id: &str,
    reason: impl Into<Reason>,
) -> Result<Option<Job>, JobError> {
    let now = utc_now_str();
    let (failure_reason, sealed_reason) = match reason.into() {
        Reason::Plain(reason) => (Some(reason), None),
        Reason::Sealed(reason) => (None, Some(reason)),
    };
    let cause = failure_reason
        .as_ref()
        .map_or(String::new(), |reason| format!(" due to {reason}"));
    let ended = store_of(device)
        .mark_ended(job_id, |job| {
            job.status = JobStatus::Failed;
            job.failure_reason = failure_reason;
            job.sealed_reason = sealed_reason;
            job.updated_at = Some(now);
        })
        .await;
    let job = match ended {
        Ok(job) => job,
        Err(JobError::AlreadyEnded(..)) => return Ok(None),
        Err(error) => return Err(error),
    };
    log_job_error(
        &device.settings,
        &format!("Job {job_id} failed at {}{cause}", verbose_name(job.stage)),
    );
    Ok(Some(job))
}

/// The status of a job at the stage
fn get_status_of(stage: Stage) -> JobStatus {
    match stage {
        Stage::RegQ | Stage::RegW | Stage::PreProcQ | Stage::ExecQ => JobStatus::Pending,
        Stage::FinalW => JobStatus::Successful,
        _ => JobStatus::Executing,
    }
}

/// The timestamps after the job enters the stage at the time
fn get_timestamps(job: &Job, stage: Stage, now: &str) -> Timestamps {
    let mut timestamps = job.timestamps.clone().unwrap_or_default();
    let set = |pair: &mut Option<TimestampPair>, is_start: bool| {
        let pair = pair.get_or_insert_default();
        let value = Some(now.to_owned());
        if is_start {
            pair.started = value;
        } else {
            pair.finished = value;
        }
    };
    match stage {
        Stage::RegQ => {}
        Stage::RegW => set(&mut timestamps.registration, true),
        Stage::PreProcQ => set(&mut timestamps.registration, false),
        Stage::PreProcW => set(&mut timestamps.pre_processing, true),
        Stage::ExecQ => set(&mut timestamps.pre_processing, false),
        Stage::ExecW => set(&mut timestamps.execution, true),
        Stage::PstProcQ => set(&mut timestamps.execution, false),
        Stage::PstProcW => set(&mut timestamps.post_processing, true),
        Stage::FinalQ => {
            set(&mut timestamps.post_processing, false);
            set(&mut timestamps.final_, true);
        }
        Stage::FinalW => set(&mut timestamps.final_, false),
    }
    timestamps
}
