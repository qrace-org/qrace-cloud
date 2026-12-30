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

//! What a worker does for each device in turn: tells the cloud what it kept for it, keeps the
//! device's jobs, recalibrations and nonces right, and runs the next step of a job, or a due
//! recalibration

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};

use crate::libs::circuits::CircuitPool;
use crate::libs::cloud::send_kept_events;
use crate::libs::db::DbError;
use crate::libs::scheduler::{Limits, Work};
use crate::services::access::nonces;
use crate::services::bookings;
use crate::services::devices::{DeviceResources, switch};
use crate::services::jobs::{JobError, steps, upkeep};
use crate::services::recalibration;

/// Why the dispatcher could not go on
#[derive(Debug, thiserror::Error)]
pub enum DispatchError {
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Job(#[from] JobError),
}

/// Claims and runs the work of its devices: the heavy work, a device's recalibrations,
/// preprocessing and executions; the light work, every device's postprocessing
pub struct Dispatcher {
    pub devices: Vec<DeviceResources>,
    should_run_heavy: bool,
    should_run_light: bool,
    /// a heavy worker runs one device, which switching off stops
    pub should_wait_while_offline: bool,
    pool: CircuitPool,
    // by device, the time before which the cloud, found unreachable, is not tried
    cloud_retry_times: HashMap<String, Instant>,
}

impl Dispatcher {
    /// A dispatcher of the devices' heavy work, light work or both
    pub fn new(
        devices: Vec<DeviceResources>,
        should_run_heavy: bool,
        should_run_light: bool,
        pool: CircuitPool,
    ) -> Self {
        Self {
            devices,
            should_run_heavy,
            should_run_light,
            should_wait_while_offline: true,
            pool,
            cloud_retry_times: HashMap::new(),
        }
    }

    /// The seconds to the bookings' next change in which jobs may execute, at most the
    /// shortest of its devices' QRACE_RUNNER_MAX_WORKER_WAIT_TIME
    pub async fn wait_seconds(&self) -> Result<f64, DispatchError> {
        let max_wait = self
            .devices
            .iter()
            .map(|device| device.settings.max_worker_wait_time)
            .fold(f64::INFINITY, f64::min);
        let next = self.find_next_change().await?;
        Ok(match next {
            None => max_wait,
            Some(time) => {
                let seconds = (time - Utc::now()).num_microseconds().unwrap_or(0) as f64 / 1e6;
                seconds.min(max_wait)
            }
        })
    }

    /// Runs the device's next piece of work; whether there was one
    pub async fn run_next(
        &mut self,
        index: usize,
        limits: &mut Limits,
    ) -> Result<bool, DispatchError> {
        let device = self.devices[index].clone();
        let pool = self.pool.clone();
        // for telling the cloud of the kept events and of overdue jobs
        limits.allow(device.settings.cloud_response_timeout);
        self.sync_with_cloud(&device).await?;
        clean_up(&device).await?;
        if self.should_run_light && steps::postprocess_next(&device, &pool, limits).await? {
            return Ok(true);
        }
        if !self.should_run_heavy {
            return Ok(false);
        }
        if self.should_wait_while_offline && switch::is_off(&device.db, device.name()).await? {
            return Ok(false);
        }
        // recalibration last, when the device has no job to run
        Ok(steps::execute_next(&device, &pool, limits).await?
            || steps::preprocess_next(&device, &pool, limits).await?
            || recalibration::run_due(&device, &pool, limits).await?)
    }

    /// Sends the cloud the device's kept events and, from its heavy worker, keeps it connected so
    /// that the cloud counts it online; after a failure not again for the longest reconnection
    /// delay
    async fn sync_with_cloud(&mut self, device: &DeviceResources) -> Result<(), DispatchError> {
        let Some(cloud) = device.cloud.as_deref() else {
            return Ok(());
        };
        let name = device.name();
        if let Some(retry) = self.cloud_retry_times.get(name)
            && Instant::now() < *retry
        {
            return Ok(());
        }
        let mut is_reached = send_kept_events(&device.db, cloud, Some(0)).await?;
        if is_reached && self.should_run_heavy {
            is_reached = cloud.ensure_connected().await;
        }
        if !is_reached {
            self.postpone_cloud(device);
        }
        Ok(())
    }

    /// When the bookings next change which waiting job of any device may execute
    async fn find_next_change(&self) -> Result<Option<DateTime<Utc>>, DispatchError> {
        let mut next: Option<DateTime<Utc>> = None;
        if self.should_run_heavy {
            for device in &self.devices {
                if let Some(time) = upkeep::next_change_at(device).await? {
                    next = match next {
                        Some(other) => Some(other.min(time)),
                        None => Some(time),
                    };
                }
            }
        }
        Ok(next)
    }

    /// Leaves the cloud untried for the device until its longest reconnection delay has passed
    fn postpone_cloud(&mut self, device: &DeviceResources) {
        let delay =
            Duration::try_from_secs_f64(device.settings.cloud_max_reconnection_delay.max(0.0))
                .unwrap_or_default();
        if let Some(retry) = Instant::now().checked_add(delay) {
            self.cloud_retry_times
                .insert(device.name().to_owned(), retry);
        }
    }
}

/// Fails the device's jobs that are out of time, and deletes what has expired
async fn clean_up(device: &DeviceResources) -> Result<(), DispatchError> {
    upkeep::fail_overdue(device).await?;
    upkeep::fail_queued_too_long(device).await?;
    nonces::delete_expired(&device.db).await?;
    upkeep::delete_expired(device).await?;
    bookings::delete_expired(&device.db, &device.settings).await?;
    recalibration::delete_expired(device).await?;
    Ok(())
}

// the trait the scheduler lib declares for the work it runs, so that the lib need not know
// of jobs or recalibrations
impl Work for Dispatcher {
    type Error = DispatchError;

    fn wakeups(&self) -> (Vec<PathBuf>, Vec<&'static str>) {
        let folders = self
            .devices
            .iter()
            .map(|device| device.settings.wakeups_dir())
            .collect();
        let mut kinds = Vec::new();
        if self.should_run_heavy {
            kinds.push("heavy");
        }
        if self.should_run_light {
            kinds.push("light");
        }
        (folders, kinds)
    }

    fn device_count(&self) -> usize {
        self.devices.len()
    }

    async fn run_next(
        &mut self,
        device: usize,
        limits: &mut Limits,
    ) -> Result<bool, DispatchError> {
        Dispatcher::run_next(self, device, limits).await
    }

    async fn wait_seconds(&self) -> Result<f64, DispatchError> {
        Dispatcher::wait_seconds(self).await
    }
}
