// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! When a waiting job is likely to start: what comes before it, gone through as the worker will

use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};

use crate::libs::db::sql::Row;
use crate::libs::db::{Db, DbError};
use crate::services::bookings::{self, Booking, BookingColumn, BookingQuery, Holder, TaskType};
use crate::services::jobs::queue::{ENDED, get_seconds_between};

/// A job that waits for the device
#[derive(Debug, Clone, Default)]
pub struct WaitingJob {
    pub id: String,
    /// its user, and the project that it is for
    pub holders: Vec<Holder>,
    /// how long it is likely to run
    pub seconds: f64,
    /// whether it waits for the time outside bookings, also in one of its user's
    pub is_booking_excluded: bool,
}

/// What a device has before it
#[derive(Debug, Clone)]
pub struct Agenda {
    /// now, or when the job that runs is likely to end
    pub free_at: DateTime<Utc>,
    /// the oldest first
    pub jobs: Vec<WaitingJob>,
    /// those that have not ended
    pub bookings: Vec<Booking>,
    /// how long those who a booking is for may leave it unused before others' jobs run in it
    pub max_idle: TimeDelta,
    /// by user and by project, when they last had a job running
    pub last_runs: HashMap<Holder, DateTime<Utc>>,
}

impl Agenda {
    /// The agenda of the device from now on. Jobs whose key is not encrypted for the runner of the public key
    /// are not in it, as nobody knows when they get one
    pub async fn read(
        db: &Db,
        device_name: &str,
        runner: Option<&str>,
        max_idle: TimeDelta,
        now: DateTime<Utc>,
    ) -> Result<Self, DbError> {
        let unended = BookingQuery {
            min_end_utc: Some(now),
            sort: vec![(BookingColumn::StartUtc, false)],
            ..BookingQuery::default()
        };
        let mut bookings = bookings::list(db, device_name, &unended).await?;
        // one that nobody has approved by its start holds nothing any more
        bookings.retain(|booking| !booking.is_pending || booking.start_utc > now);
        let mut agenda = Self {
            free_at: now,
            jobs: fetch_waiting(db, device_name, runner).await?,
            bookings,
            max_idle,
            last_runs: HashMap::new(),
        };
        if let Some(booking) = bookings::active(db, device_name, now).await? {
            let active_at = bookings::holder_active_at(db, device_name, &booking, now).await?;
            agenda.note_run(booking.get_holder(), active_at);
        }
        if let Some((holders, end)) = fetch_running(db, device_name).await? {
            agenda.free_at = end.max(now);
            agenda.note_run(holders, agenda.free_at);
        }
        Ok(agenda)
    }

    /// When the job is likely to start; none if it does not wait
    pub fn find_start(mut self, job_id: &str) -> Option<DateTime<Utc>> {
        // My times are in your hand. (Psalm 31:15)
        let mut time = self.free_at;
        loop {
            let Some(index) = self.find_next_job(time) else {
                time = self.find_next_change(time)?;
                continue;
            };
            let job = self.jobs.remove(index);
            if job.id == job_id {
                return Some(time);
            }
            time = add_seconds(time, job.seconds)?;
            self.note_run(job.holders, time);
        }
    }

    /// The place among the jobs of the one that the bookings let run at the time, by the rules of
    /// [`claim_next_execution`](crate::services::jobs::queue::claim_next_execution)
    fn find_next_job(&self, time: DateTime<Utc>) -> Option<usize> {
        let mut bookings = self.bookings.iter();
        let active = bookings.find(|booking| booking.start_utc <= time && time < booking.end_utc);
        if let Some(booking) = active {
            let left = get_seconds_between(time, booking.end_utc);
            let holder = booking.get_holder_of_jobs();
            let own = self.jobs.iter().position(|job| {
                job.holders.iter().any(|of| Some(of) == holder.as_ref())
                    && !job.is_booking_excluded
                    && job.seconds <= left
            });
            if own.is_some() || time < self.find_idle_end(booking) {
                return own;
            }
        }
        let starts = self.bookings.iter().map(|booking| booking.start_utc);
        let left = match starts.filter(|start| *start > time).min() {
            Some(start) => get_seconds_between(time, start),
            None => f64::INFINITY,
        };
        self.jobs.iter().position(|job| job.seconds <= left)
    }

    /// When the bookings next change which job may run
    fn find_next_change(&self, time: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let changes = self.bookings.iter().flat_map(|booking| {
            let idle_end = self.find_idle_end(booking).min(booking.end_utc);
            [booking.start_utc, idle_end, booking.end_utc]
        });
        changes.filter(|change| *change > time).min()
    }

    /// From when on the jobs of others run in the booking, if those whom it is for have none
    fn find_idle_end(&self, booking: &Booking) -> DateTime<Utc> {
        if booking.is_for(TaskType::Calibration) {
            return booking.end_utc;
        }
        let last_run = booking
            .get_holder()
            .and_then(|holder| self.last_runs.get(&holder))
            .map_or(booking.start_utc, |end| booking.start_utc.max(*end));
        last_run
            .checked_add_signed(self.max_idle)
            .unwrap_or(booking.end_utc)
    }

    /// Notes until when a job of these ran
    fn note_run(&mut self, holders: impl IntoIterator<Item = Holder>, end: DateTime<Utc>) {
        for holder in holders {
            self.last_runs.insert(holder, end);
        }
    }
}

/// The device's jobs that wait to run, compiled or not, the oldest first
async fn fetch_waiting(
    db: &Db,
    device_name: &str,
    runner: Option<&str>,
) -> Result<Vec<WaitingJob>, DbError> {
    let sql = format!(
        "SELECT job_id, user_id, project_id, estimated_duration, is_booking_excluded FROM job \
         WHERE device_name = $1 AND stage IN ('PRE_PROC_Q', 'PRE_PROC_W', 'EXEC_Q') \
         AND status NOT IN {ENDED} AND (sealed_for IS NULL OR sealed_for = $2) ORDER BY created_at"
    );
    let rows = db.fetch(&sql, &[device_name.into(), runner.into()]).await?;
    rows.iter().map(read_waiting).collect()
}

/// Whose the job is that the device runs, and when it is likely to end
async fn fetch_running(
    db: &Db,
    device_name: &str,
) -> Result<Option<(Vec<Holder>, DateTime<Utc>)>, DbError> {
    let sql = format!(
        "SELECT user_id, project_id, claimed_at, estimated_duration FROM job \
         WHERE device_name = $1 AND stage = 'EXEC_W' AND status NOT IN {ENDED}"
    );
    let rows = db.fetch(&sql, &[device_name.into()]).await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let started_at = row.time(2)?;
    let seconds = row.opt_float(3)?.unwrap_or(0.0);
    let end = add_seconds(started_at, seconds).unwrap_or(started_at);
    Ok(Some((read_holders(row, 0)?, end)))
}

/// The waiting job of a row of [`fetch_waiting`]
fn read_waiting(row: &Row) -> Result<WaitingJob, DbError> {
    Ok(WaitingJob {
        id: row.text(0)?,
        holders: read_holders(row, 1)?,
        seconds: row.opt_float(3)?.unwrap_or(0.0),
        is_booking_excluded: row.bool(4)?,
    })
}

/// Whose a job is, by the ids of its user and its project from a column on
fn read_holders(row: &Row, column: usize) -> Result<Vec<Holder>, DbError> {
    let (user_id, project_id) = (row.opt_text(column)?, row.opt_text(column + 1)?);
    Ok(Holder::list_of_job(
        user_id.as_deref(),
        project_id.as_deref(),
    ))
}

/// The time that many seconds later; none if it is further away than a time can be
fn add_seconds(time: DateTime<Utc>, seconds: f64) -> Option<DateTime<Utc>> {
    let duration = std::time::Duration::try_from_secs_f64(seconds).ok()?;
    time.checked_add_signed(TimeDelta::from_std(duration).ok()?)
}
