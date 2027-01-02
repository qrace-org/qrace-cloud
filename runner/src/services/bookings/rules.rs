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

//! What a user may book and cancel: the device's limits on a booking's start, length and
//! number a day, and no booking over another

use chrono::{DateTime, Days, NaiveTime, TimeDelta, Utc};

use crate::libs::config::DeviceSettings;
use crate::libs::config::pyjson::float_repr;
use crate::libs::db::{Db, DbError, ImmediateTransaction};
use crate::libs::validation::values::{python_naive_time, python_time};
use crate::services::bookings::store::{
    delete_ended_before, delete_pending, delete_undecided, set_approved, take,
};
use crate::services::bookings::{Booking, TaskType, delete, get, insert, overlapping};

/// Why a booking was refused
#[derive(Debug, thiserror::Error)]
pub enum BookingError {
    /// one the device's limits do not allow
    #[error("{0}")]
    Refused(String),
    /// one over another
    #[error("{0}")]
    Conflict(String),
    /// one past the user's bookings a day, or a cancellation of one that has started
    #[error("{0}")]
    Limit(String),
    #[error("{0}")]
    NotFound(String),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error("{0}")]
    Unexpected(String),
}

/// Books the device for the user, or for the project if one is given, within the device's limits and
/// where no one else has it. One for calibration is pending until it is approved
pub async fn book(
    db: &Db,
    settings: &DeviceSettings,
    (user_id, project_id): (String, Option<String>),
    task_types: Vec<TaskType>,
    (start, end): (DateTime<Utc>, DateTime<Utc>),
) -> Result<Booking, BookingError> {
    let booking = Booking {
        id: uuid::Uuid::new_v4().to_string(),
        device_name: settings.default_prefix.clone(),
        user_id: Some(user_id),
        project_id,
        start_utc: start,
        end_utc: end,
        total_duration: check_times(settings, start, end)?,
        is_pending: task_types.contains(&TaskType::Calibration),
        task_types,
    };
    let mut transaction = db.begin_immediate().await?;
    place(&mut transaction, settings, &booking).await?;
    transaction.commit().await?;
    Ok(booking)
}

/// Moves a booking of the user's, or anyone's for an admin, to other times, by the rules of a new
/// one, unless it has started; one that is refused stays as it is. One for calibration is pending again
pub async fn change(
    db: &Db,
    settings: &DeviceSettings,
    booking_id: &str,
    (user_id, is_admin): (&str, bool),
    (start, end): (DateTime<Utc>, DateTime<Utc>),
) -> Result<Booking, BookingError> {
    let device_name = &settings.default_prefix;
    let old = find_own(db, device_name, booking_id, user_id, is_admin).await?;
    check_not_started(&old, settings.utc_now())?;
    let booking = Booking {
        start_utc: start,
        end_utc: end,
        total_duration: check_times(settings, start, end)?,
        is_pending: old.is_for(TaskType::Calibration),
        ..old
    };
    let mut transaction = db.begin_immediate().await?;
    if !take(&mut transaction, device_name, booking_id).await? {
        return Err(get_not_found(booking_id));
    }
    place(&mut transaction, settings, &booking).await?;
    transaction.commit().await?;
    Ok(booking)
}

/// Cancels the user's booking, or anyone's for an admin, unless it has started. An admin cancels one for
/// calibration also while it is under way, as it keeps everything else from the device
pub async fn cancel(
    db: &Db,
    settings: &DeviceSettings,
    booking_id: &str,
    user_id: &str,
    is_admin: bool,
) -> Result<(), BookingError> {
    let device_name = &settings.default_prefix;
    let booking = find_own(db, device_name, booking_id, user_id, is_admin).await?;
    let now = settings.utc_now();
    let is_stoppable = is_admin && booking.is_for(TaskType::Calibration) && now <= booking.end_utc;
    if !is_stoppable {
        check_not_started(&booking, now)?;
    }
    delete(db, device_name, booking_id).await?;
    Ok(())
}

/// Approves a booking that has not started, or leaves it approved. One that has other times by now, to the
/// millisecond that a cloud keeps, is as if it were not there
pub async fn approve(
    db: &Db,
    settings: &DeviceSettings,
    booking_id: &str,
    (start, end): (DateTime<Utc>, DateTime<Utc>),
) -> Result<(), BookingError> {
    let found = get(db, &settings.default_prefix, booking_id).await?;
    let booking = found.filter(|booking| {
        booking.start_utc.timestamp_millis() == start.timestamp_millis()
            && booking.end_utc.timestamp_millis() == end.timestamp_millis()
    });
    let booking = booking.ok_or_else(|| get_not_found(booking_id))?;
    if !set_approved(db, &booking, settings.utc_now()).await? {
        return Err(get_not_found(booking_id));
    }
    Ok(())
}

/// Deletes a booking that waits for approval
pub async fn decline(
    db: &Db,
    settings: &DeviceSettings,
    booking_id: &str,
) -> Result<(), BookingError> {
    if !delete_pending(db, &settings.default_prefix, booking_id).await? {
        return Err(get_not_found(booking_id));
    }
    Ok(())
}

/// Deletes the device's bookings that ended over QRACE_RUNNER_PAST_BOOKING_DAYS ago, if it is set, and
/// those that start before anyone has approved them
pub async fn delete_expired(db: &Db, settings: &DeviceSettings) -> Result<(), DbError> {
    delete_undecided(db, &settings.default_prefix, settings.utc_now()).await?;
    let expired_at = settings
        .past_booking_days
        .and_then(TimeDelta::try_days)
        .and_then(|days| settings.utc_now().checked_sub_signed(days));
    if let Some(expired_at) = expired_at {
        delete_ended_before(db, &settings.default_prefix, expired_at).await?;
    }
    Ok(())
}

/// The seconds from `start` to `end`, refused if the device's limits do not allow them
fn check_times(
    settings: &DeviceSettings,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<f64, BookingError> {
    let now = settings.utc_now();
    // a second's grace, for a booking that is to start now
    if let Some(floor) = now.checked_sub_signed(TimeDelta::seconds(1))
        && start < floor
    {
        return Err(BookingError::Refused(format!(
            "start_utc ({}) is in the past",
            python_time(start)
        )));
    }
    let duration = get_duration_seconds(start, end);
    if duration > settings.max_time_slot_length {
        return Err(BookingError::Refused(format!(
            "duration is beyond the limit of {} seconds",
            float_repr(settings.max_time_slot_length)
        )));
    }
    if duration < settings.min_time_slot_length {
        return Err(BookingError::Refused(format!(
            "duration is too short compared to the minimum of {} seconds",
            float_repr(settings.min_time_slot_length)
        )));
    }
    Ok(duration)
}

/// The seconds from the one time to the other
fn get_duration_seconds(from: DateTime<Utc>, to: DateTime<Utc>) -> f64 {
    let span = to - from;
    match span.num_microseconds() {
        Some(micros) => micros as f64 / 1e6,
        None => span.num_seconds() as f64,
    }
}

/// The start and the end of the day, in UTC, that the time is in
fn get_day_of(time: DateTime<Utc>) -> Result<(DateTime<Utc>, DateTime<Utc>), BookingError> {
    let day_start = time.date_naive().and_time(NaiveTime::MIN).and_utc();
    let day_end = day_start
        .checked_add_days(Days::new(1))
        .ok_or_else(|| BookingError::Unexpected("date value out of range".to_owned()))?;
    Ok((day_start, day_end))
}

/// Adds the booking, unless it is over another or past its user's bookings of the day
async fn place(
    transaction: &mut ImmediateTransaction,
    settings: &DeviceSettings,
    booking: &Booking,
) -> Result<(), BookingError> {
    let (device_name, start) = (&booking.device_name, booking.start_utc);
    check_free(transaction, device_name, start, booking.end_utc).await?;
    if let Some(user_id) = &booking.user_id {
        check_daily_limit(transaction, settings, user_id, get_day_of(start)?).await?;
    }
    insert(transaction, booking).await?;
    Ok(())
}

/// Refuses a period that another booking has some of
async fn check_free(
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<(), BookingError> {
    let others = overlapping(transaction, device_name, start, end, None).await?;
    if let Some(other) = others.first() {
        return Err(BookingError::Conflict(format!(
            "booking conflicts with another booking at {} to {}",
            python_naive_time(other.start_utc),
            python_naive_time(other.end_utc)
        )));
    }
    Ok(())
}

/// Refuses a booking past the user's bookings of its day
async fn check_daily_limit(
    transaction: &mut ImmediateTransaction,
    settings: &DeviceSettings,
    user_id: &str,
    (day_start, day_end): (DateTime<Utc>, DateTime<Utc>),
) -> Result<(), BookingError> {
    let of_the_day = overlapping(
        transaction,
        &settings.default_prefix,
        day_start,
        day_end,
        Some(user_id),
    )
    .await?;
    if i64::try_from(of_the_day.len()).unwrap_or(i64::MAX) >= settings.max_slots_per_day {
        return Err(BookingError::Limit(format!(
            "you have exceeded the maximum {} bookings per day for {}-{}",
            settings.max_slots_per_day,
            python_time(day_start),
            python_time(day_end)
        )));
    }
    Ok(())
}

/// The booking of the id that the user may change or cancel
pub async fn find_own(
    db: &Db,
    device_name: &str,
    booking_id: &str,
    user_id: &str,
    is_admin: bool,
) -> Result<Booking, BookingError> {
    match get(db, device_name, booking_id).await? {
        // to anyone else, another's booking is as if it were not there
        Some(booking) if is_admin || booking.user_id.as_deref() == Some(user_id) => Ok(booking),
        _ => Err(get_not_found(booking_id)),
    }
}

/// The error of a booking that is not there
fn get_not_found(booking_id: &str) -> BookingError {
    BookingError::NotFound(format!("the booking of id {booking_id} was not found"))
}

/// Refuses to touch a booking that is under way or over
fn check_not_started(booking: &Booking, now: DateTime<Utc>) -> Result<(), BookingError> {
    let booking_id = &booking.id;
    if booking.start_utc <= now && now <= booking.end_utc {
        return Err(BookingError::Limit(format!(
            "the booking of id {booking_id} is already active"
        )));
    }
    if booking.end_utc < now {
        return Err(BookingError::Limit(format!(
            "the booking of id {booking_id} is already complete"
        )));
    }
    Ok(())
}
