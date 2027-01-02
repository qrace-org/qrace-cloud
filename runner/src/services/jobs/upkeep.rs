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

//! What a worker keeps right of a device's jobs between steps: the jobs failed for their time
//! limits, those deleted once expired, and when the bookings next let one execute

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};

use crate::libs::config::DeviceSettings;
use crate::libs::config::folders::delete_job_files;
use crate::libs::db::{Db, DbError};
use crate::libs::executor::get_expt_metadata_file;
use crate::services::bookings;
use crate::services::devices::DeviceResources;
use crate::services::jobs::steps::{fail_job, ignore_deletion};
use crate::services::jobs::tasks::TaskError;
use crate::services::jobs::{JobError, Stage, queue, store_of};

/// Fails the device's jobs whose stage has run past its timeout, as their worker died
pub async fn fail_overdue(device: &DeviceResources) -> Result<(), JobError> {
    let settings = &device.settings;
    let timeouts = [
        (Stage::PreProcW, settings.max_preprocessing_time),
        (Stage::ExecW, settings.max_execution_time),
        (Stage::PstProcW, settings.max_postprocessing_time),
    ];
    let now = Utc::now();
    let mut cutoffs = Vec::new();
    for (stage, timeout) in timeouts {
        if let Some(cutoff) = get_cutoff(now, timeout) {
            cutoffs.push((stage, cutoff));
        }
    }
    for job_id in queue::overdue_ids(&device.db, device.name(), &cutoffs).await? {
        fail_if_there(device, &job_id, "timed out").await?;
    }
    Ok(())
}

/// Fails the device's preprocessed jobs that have waited past QRACE_RUNNER_MAX_EXECUTION_QUEUE_TIME
/// to execute, and those of encrypted projects that have waited as long for their key
pub async fn fail_queued_too_long(device: &DeviceResources) -> Result<(), JobError> {
    let seconds = device.settings.max_execution_queue_time;
    let Some(cutoff) = get_cutoff(Utc::now(), seconds) else {
        return Ok(());
    };
    for job_id in queue::queued_since_before(&device.db, device.name(), cutoff).await? {
        let reason = format!("waited longer than {seconds} s to execute");
        fail_if_there(device, &job_id, &reason).await?;
    }
    // a worker that was started by hand has no key, and does not know which jobs another one can open
    let Some(runner) = device.public_key() else {
        return Ok(());
    };
    for job_id in queue::locked_since_before(&device.db, device.name(), runner, cutoff).await? {
        let reason = format!("waited longer than {seconds} s for its key");
        fail_if_there(device, &job_id, &reason).await?;
    }
    Ok(())
}

/// Deletes the device's jobs that ended over QRACE_RUNNER_JOBS_STORE_TTL ago, and their files
pub async fn delete_expired(device: &DeviceResources) -> Result<(), JobError> {
    let ttl = Duration::try_from_secs_f64(device.settings.jobs_store_ttl.max(0.0))
        .unwrap_or(Duration::from_secs(u32::MAX.into()));
    for (job_id, folder) in store_of(device).delete_expired(ttl).await? {
        if let Err(error) = delete_job_files(&device.settings, &job_id, folder.as_deref()) {
            tracing::warn!("cannot delete the files of job {job_id}: {error}");
        }
    }
    Ok(())
}

/// How long those who a booking is for may leave it unused before others' jobs run in it
pub(crate) fn get_max_idle_time(settings: &DeviceSettings) -> TimeDelta {
    TimeDelta::try_seconds(settings.max_idle_time).unwrap_or(TimeDelta::MAX)
}

/// When the bookings next change which waiting job may execute, if one waits
pub async fn next_change_at(device: &DeviceResources) -> Result<Option<DateTime<Utc>>, DbError> {
    let db: &Db = &device.db;
    let name = device.name();
    if !queue::has_waiting(db, name, Stage::ExecQ).await? {
        return Ok(None);
    }
    let now = Utc::now();
    let mut times = Vec::new();
    if let Some(booking) = bookings::active(db, name, now).await? {
        times.push(booking.end_utc);
        let active_at = bookings::holder_active_at(db, name, &booking, now).await?;
        times.extend(active_at.checked_add_signed(get_max_idle_time(&device.settings)));
    }
    if let Some(booking) = bookings::next(db, name, now).await? {
        times.push(booking.start_utc);
    }
    Ok(times.into_iter().filter(|time| *time > now).min())
}

/// Sends the preprocessed jobs that have no experiments' metadata, as those the Python
/// runner pickled, back to preprocessing, from their uploaded files
pub async fn requeue_without_metadata(device: &DeviceResources) -> Result<(), DbError> {
    let pool = device.settings.preprocessed_job_pool();
    for job_id in queue::waiting_ids(&device.db, device.name(), Stage::ExecQ).await? {
        if get_expt_metadata_file(&job_id, &pool).exists() {
            continue;
        }
        let moved = queue::move_waiting(
            &device.db,
            device.name(),
            &job_id,
            Stage::ExecQ,
            Stage::PreProcQ,
        )
        .await?;
        if moved {
            tracing::info!("job {job_id} has no experiments' metadata, so is preprocessed again");
            let _ = std::fs::remove_file(pool.join(format!("{job_id}-expt-metadata.pickle")));
        }
    }
    Ok(())
}

/// The time `limit` seconds before `now`; none for a limit of 0, which is no limit
fn get_cutoff(now: DateTime<Utc>, limit: i64) -> Option<DateTime<Utc>> {
    if limit <= 0 {
        return None;
    }
    now.checked_sub_signed(TimeDelta::try_seconds(limit)?)
}

/// Fails the job for the reason, unless it has been deleted
async fn fail_if_there(
    device: &DeviceResources,
    job_id: &str,
    reason: &str,
) -> Result<(), JobError> {
    ignore_deletion(
        job_id,
        fail_job(device, job_id, reason)
            .await
            .map_err(TaskError::from),
    )
}
