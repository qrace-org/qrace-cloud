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

//! When a device recalibrates: first as its API starts, then as scheduled

use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::libs::config::DeviceSettings;
use crate::libs::config::folders::wake_workers;
use crate::libs::db::{Db, DbError};
use crate::services::recalibration;

/// The first recalibration is now or, where the settings say not to recalibrate at
/// start, an interval from now, unless one scheduled before is due sooner
pub async fn restart(db: &Db, settings: &DeviceSettings) -> Result<(), DbError> {
    let interval = settings.default_recalibration_interval;
    let mut first_at = Utc::now();
    if !settings.should_recalibrate_at_start {
        first_at = add_positive_seconds(first_at, interval);
    }
    // else a device restarted more often than its interval would never recalibrate
    if let Some(scheduled) = recalibration::next(db, &settings.default_prefix).await? {
        first_at = first_at.min(scheduled.due_at);
    }
    schedule_next(db, settings, first_at, interval).await
}

/// Schedules the device's next recalibration in place of those scheduled, and wakes its
/// heavy worker for it
pub async fn schedule_next(
    db: &Db,
    settings: &DeviceSettings,
    due_at: DateTime<Utc>,
    interval: f64,
) -> Result<(), DbError> {
    let id = uuid::Uuid::new_v4().to_string();
    recalibration::schedule(db, &settings.default_prefix, &id, due_at, Some(interval)).await?;
    wake_workers(settings, "heavy");
    Ok(())
}

/// The time `seconds` after `time`, or `time` itself where that is no time
fn add_positive_seconds(time: DateTime<Utc>, seconds: f64) -> DateTime<Utc> {
    let Ok(duration) = Duration::try_from_secs_f64(seconds) else {
        return time;
    };
    let Ok(duration) = chrono::Duration::from_std(duration) else {
        return time;
    };
    time.checked_add_signed(duration).unwrap_or(time)
}
