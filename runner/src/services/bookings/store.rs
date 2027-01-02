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

//! Each device's bookings, and those the claim of a job to execute looks at

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::libs::config;
use crate::libs::db::sql::{Row, Value, page};
use crate::libs::db::{Db, DbError, ImmediateTransaction};
use crate::services::bookings::{Holder, TaskType};

/// the scope of a booking for its user
pub const INDIVIDUAL_SCOPE: &str = "individual";
/// the scope of a booking for a project
pub const PROJECT_SCOPE: &str = "project";

/// A user's booking of a device, for themselves or for a project
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(into = "ShownBooking")]
pub struct Booking {
    pub id: String,
    pub device_name: String,
    pub user_id: Option<String>,
    /// the project that it is for; without one, it is for its user
    pub project_id: Option<String>,
    pub start_utc: DateTime<Utc>,
    pub end_utc: DateTime<Utc>,
    pub total_duration: f64,
    /// what of theirs runs in it
    pub task_types: Vec<TaskType>,
    /// whether an admin of the cloud has still to approve it. It holds its time until it starts
    pub is_pending: bool,
}

impl Booking {
    /// Whether work of the type runs in it
    pub fn is_for(&self, task_type: TaskType) -> bool {
        self.task_types.contains(&task_type)
    }

    /// Whose jobs run in it; none if it is for calibration alone
    pub fn get_holder_of_jobs(&self) -> Option<Holder> {
        self.get_holder()
            .filter(|_| self.is_for(TaskType::Ordinary))
    }

    /// Who it is for; none once its user is deleted
    pub fn get_holder(&self) -> Option<Holder> {
        match &self.project_id {
            Some(id) => Some(Holder::Project(id.clone())),
            None => self.user_id.clone().map(Holder::User),
        }
    }
}

/// A booking as the API shows it
#[derive(Serialize)]
struct ShownBooking {
    id: String,
    device_name: String,
    user_id: Option<String>,
    scope: &'static str,
    project_id: Option<String>,
    #[serde(serialize_with = "serialize_time")]
    start_utc: DateTime<Utc>,
    #[serde(serialize_with = "serialize_time")]
    end_utc: DateTime<Utc>,
    total_duration: f64,
    task_types: Vec<TaskType>,
    status: &'static str,
}

impl From<Booking> for ShownBooking {
    fn from(booking: Booking) -> Self {
        Self {
            id: booking.id,
            device_name: booking.device_name,
            user_id: booking.user_id,
            scope: match booking.project_id {
                Some(_) => PROJECT_SCOPE,
                None => INDIVIDUAL_SCOPE,
            },
            project_id: booking.project_id,
            start_utc: booking.start_utc,
            end_utc: booking.end_utc,
            total_duration: booking.total_duration,
            task_types: booking.task_types,
            status: if booking.is_pending {
                "pending"
            } else {
                "approved"
            },
        }
    }
}

/// A column that bookings can be sorted by
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookingColumn {
    Id,
    DeviceName,
    UserId,
    StartUtc,
    EndUtc,
    TotalDuration,
}

impl BookingColumn {
    /// The column of the name, if the bookings have one
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "id" => Some(Self::Id),
            "device_name" => Some(Self::DeviceName),
            "user_id" => Some(Self::UserId),
            "start_utc" => Some(Self::StartUtc),
            "end_utc" => Some(Self::EndUtc),
            "total_duration" => Some(Self::TotalDuration),
            _ => None,
        }
    }

    /// The name of the column in the table and the API
    fn name(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::DeviceName => "device_name",
            Self::UserId => "user_id",
            Self::StartUtc => "start_utc",
            Self::EndUtc => "end_utc",
            Self::TotalDuration => "total_duration",
        }
    }
}

/// Which of a device's bookings to list, and how
#[derive(Debug, Clone, Default)]
pub struct BookingQuery {
    /// those starting at or after
    pub min_start_utc: Option<DateTime<Utc>>,
    /// those starting at or before
    pub max_start_utc: Option<DateTime<Utc>>,
    /// those ending at or after
    pub min_end_utc: Option<DateTime<Utc>>,
    pub user_id: Option<String>,
    pub skip: i64,
    pub limit: Option<i64>,
    /// the columns to sort by, each with whether it is descending
    pub sort: Vec<(BookingColumn, bool)>,
}

/// The bookings' rows
const BOOKING: &str = "SELECT id, device_name, user_id, project_id, start_utc, end_utc, \
                       total_duration, task_types, is_pending FROM booking";

/// The device's booking of the id, if there is one
pub async fn get(db: &Db, device_name: &str, id: &str) -> Result<Option<Booking>, DbError> {
    let rows = db
        .fetch(
            &format!("{BOOKING} WHERE device_name = $1 AND id = $2"),
            &[device_name.into(), id.into()],
        )
        .await?;
    rows.first().map(read_booking).transpose()
}

/// Deletes the device's booking of the id, if there is one
pub async fn delete(db: &Db, device_name: &str, id: &str) -> Result<(), DbError> {
    db.execute(
        "DELETE FROM booking WHERE device_name = $1 AND id = $2",
        &[device_name.into(), id.into()],
    )
    .await?;
    Ok(())
}

/// Deletes the device's bookings that ended before the time
pub(crate) async fn delete_ended_before(
    db: &Db,
    device_name: &str,
    time: DateTime<Utc>,
) -> Result<(), DbError> {
    db.execute(
        "DELETE FROM booking WHERE device_name = $1 AND end_utc < $2",
        &[device_name.into(), time.into()],
    )
    .await?;
    Ok(())
}

/// Deletes the device's bookings that nobody has approved by the time that they start
pub(crate) async fn delete_undecided(
    db: &Db,
    device_name: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    db.execute(
        "DELETE FROM booking WHERE device_name = $1 AND is_pending = $2 AND start_utc <= $3",
        &[device_name.into(), true.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// Deletes the device's bookings for calibration of the user that have not ended
pub async fn delete_calibrations_of(
    db: &Db,
    device_name: &str,
    user_id: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let calibration = format!("%{}%", TaskType::Calibration.name());
    db.execute(
        "DELETE FROM booking WHERE device_name = $1 AND user_id = $2 AND end_utc > $3 \
         AND task_types LIKE $4",
        &[
            device_name.into(),
            user_id.into(),
            now.into(),
            (&calibration).into(),
        ],
    )
    .await?;
    Ok(())
}

/// Deletes the device's bookings for the project that have not ended
pub async fn delete_of_project(
    db: &Db,
    device_name: &str,
    project_id: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    db.execute(
        "DELETE FROM booking WHERE device_name = $1 AND project_id = $2 AND end_utc > $3",
        &[device_name.into(), project_id.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// Approves the booking, if it has not started and still has these times; whether it did. One that is approved
/// already stays so, as the cloud may ask twice
pub(crate) async fn set_approved(
    db: &Db,
    booking: &Booking,
    now: DateTime<Utc>,
) -> Result<bool, DbError> {
    let changed = db
        .execute(
            "UPDATE booking SET is_pending = $1 WHERE device_name = $2 AND id = $3 \
             AND start_utc = $4 AND end_utc = $5 AND start_utc > $6",
            &[
                false.into(),
                (&booking.device_name).into(),
                (&booking.id).into(),
                booking.start_utc.into(),
                booking.end_utc.into(),
                now.into(),
            ],
        )
        .await?;
    Ok(changed > 0)
}

/// Deletes the device's booking of the id, if it waits for approval; whether it did
pub(crate) async fn delete_pending(db: &Db, device_name: &str, id: &str) -> Result<bool, DbError> {
    let deleted = db
        .execute(
            "DELETE FROM booking WHERE device_name = $1 AND id = $2 AND is_pending = $3",
            &[device_name.into(), id.into(), true.into()],
        )
        .await?;
    Ok(deleted > 0)
}

/// The device's bookings that the query asks for
pub async fn list(
    db: &Db,
    device_name: &str,
    query: &BookingQuery,
) -> Result<Vec<Booking>, DbError> {
    let (sql, values) = get_list_query(db, device_name, query);
    let rows = db.fetch(&sql, &values).await?;
    rows.iter().map(read_booking).collect()
}

/// The device's bookings that overlap the period, of the user if one is given
pub async fn overlapping(
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    user_id: Option<&str>,
) -> Result<Vec<Booking>, DbError> {
    let mut sql = format!("{BOOKING} WHERE device_name = $1 AND start_utc < $2 AND end_utc > $3");
    let mut values = vec![Value::from(device_name), end.into(), start.into()];
    if let Some(user_id) = user_id {
        values.push(user_id.into());
        sql += " AND user_id = $4";
    }
    let rows = transaction.fetch(&sql, &values).await?;
    rows.iter().map(read_booking).collect()
}

/// Writes a new booking within the transaction
pub async fn insert(
    transaction: &mut ImmediateTransaction,
    booking: &Booking,
) -> Result<(), DbError> {
    transaction
        .execute(
            "INSERT INTO booking (id, device_name, user_id, project_id, start_utc, end_utc, \
             total_duration, task_types, is_pending) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            &[
                (&booking.id).into(),
                (&booking.device_name).into(),
                booking.user_id.as_deref().into(),
                booking.project_id.as_deref().into(),
                booking.start_utc.into(),
                booking.end_utc.into(),
                booking.total_duration.into(),
                (&write_task_types(&booking.task_types)).into(),
                booking.is_pending.into(),
            ],
        )
        .await?;
    Ok(())
}

/// Removes a booking in a transaction; false if there is none
pub(crate) async fn take(
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    id: &str,
) -> Result<bool, DbError> {
    let removed = transaction
        .execute(
            "DELETE FROM booking WHERE device_name = $1 AND id = $2",
            &[device_name.into(), id.into()],
        )
        .await?;
    Ok(removed > 0)
}

/// The device's approved booking that now is within, ends included
pub async fn active(
    db: &Db,
    device_name: &str,
    now: DateTime<Utc>,
) -> Result<Option<Booking>, DbError> {
    let rows = db
        .fetch(
            &format!(
                "{BOOKING} WHERE device_name = $1 AND start_utc <= $2 AND end_utc >= $2 \
                 AND is_pending = $3 LIMIT 1"
            ),
            &[device_name.into(), now.into(), false.into()],
        )
        .await?;
    rows.first().map(read_booking).transpose()
}

/// The device's earliest booking that has not started
pub async fn next(
    db: &Db,
    device_name: &str,
    now: DateTime<Utc>,
) -> Result<Option<Booking>, DbError> {
    let rows = db
        .fetch(
            &format!(
                "{BOOKING} WHERE device_name = $1 AND start_utc >= $2 ORDER BY start_utc LIMIT 1"
            ),
            &[device_name.into(), now.into()],
        )
        .await?;
    rows.first().map(read_booking).transpose()
}

/// The device's first booking for calibration that is under way or to come
pub async fn next_calibration(
    db: &Db,
    device_name: &str,
    now: DateTime<Utc>,
) -> Result<Option<Booking>, DbError> {
    let calibration = format!("%{}%", TaskType::Calibration.name());
    let sql = format!(
        "{BOOKING} WHERE device_name = $1 AND end_utc >= $2 AND task_types LIKE $3 \
         AND (is_pending = $4 OR start_utc > $2) ORDER BY start_utc LIMIT 1"
    );
    let values = [
        device_name.into(),
        now.into(),
        (&calibration).into(),
        false.into(),
    ];
    let rows = db.fetch(&sql, &values).await?;
    rows.first().map(read_booking).transpose()
}

/// When a job of whose the booking is last executed, or else when the booking started
pub async fn holder_active_at(
    db: &Db,
    device_name: &str,
    booking: &Booking,
    now: DateTime<Utc>,
) -> Result<DateTime<Utc>, DbError> {
    let Some(holder) = booking.get_holder() else {
        return Ok(booking.start_utc);
    };
    let (column, id) = holder.get_job_column();
    let sql = format!(
        "SELECT stage, status, executed_at, updated_at FROM job \
         WHERE device_name = $1 AND {column} = $2 \
         AND (stage = 'EXEC_W' OR executed_at >= $3)"
    );
    let values = [device_name.into(), id.into(), booking.start_utc.into()];
    let rows = db.fetch(&sql, &values).await?;
    let mut active_at = booking.start_utc;
    for row in &rows {
        let status = row.text(1)?;
        if row.text(0)? == "EXEC_W"
            && !["failed", "successful", "cancelled"].contains(&status.as_str())
        {
            return Ok(now);
        }
        // an execution that failed or was cancelled stays at its stage, ended when
        // last written
        let ended_at = match row.opt_time(2)? {
            Some(time) => time,
            None => row.time(3)?,
        };
        active_at = active_at.max(ended_at);
    }
    Ok(active_at)
}

/// Writes a time as the API shows it, in UTC
fn serialize_time<S: serde::Serializer>(
    time: &DateTime<Utc>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&config::datetime::format_utc(*time))
}

/// The SQL and values that list the bookings the query asks for
fn get_list_query(db: &Db, device_name: &str, query: &BookingQuery) -> (String, Vec<Value>) {
    let mut sql = format!("{BOOKING} WHERE device_name = $1");
    let mut values = vec![Value::from(device_name)];
    let mut filter = |condition: &str, value: Value, sql: &mut String| {
        values.push(value);
        *sql += &format!(" AND {condition} ${}", values.len());
    };
    if let Some(time) = query.min_start_utc {
        filter("start_utc >=", time.into(), &mut sql);
    }
    if let Some(time) = query.max_start_utc {
        filter("start_utc <=", time.into(), &mut sql);
    }
    if let Some(time) = query.min_end_utc {
        filter("end_utc >=", time.into(), &mut sql);
    }
    if let Some(user_id) = &query.user_id {
        filter("user_id =", user_id.into(), &mut sql);
    }
    sql += &format_order(&query.sort);
    sql += &page(db, query.skip, query.limit, &mut values);
    (sql, values)
}

/// The `ORDER BY` clause of the columns; empty where there are none
fn format_order(sort: &[(BookingColumn, bool)]) -> String {
    if sort.is_empty() {
        return String::new();
    }
    let columns: Vec<String> = sort
        .iter()
        .map(|(column, is_descending)| {
            let order = if *is_descending { " DESC" } else { "" };
            format!("{}{order}", column.name())
        })
        .collect();
    format!(" ORDER BY {}", columns.join(", "))
}

/// The booking of a row
fn read_booking(row: &Row) -> Result<Booking, DbError> {
    Ok(Booking {
        id: row.text(0)?,
        device_name: row.text(1)?,
        user_id: row.opt_text(2)?,
        project_id: row.opt_text(3)?,
        start_utc: row.time(4)?,
        end_utc: row.time(5)?,
        total_duration: row.float(6)?,
        task_types: read_task_types(&row.text(7)?),
        is_pending: row.bool(8)?,
    })
}

/// The task types as the table has them
fn write_task_types(task_types: &[TaskType]) -> String {
    let names: Vec<&str> = task_types.iter().map(|kind| kind.name()).collect();
    names.join(",")
}

/// The task types of a row
fn read_task_types(names: &str) -> Vec<TaskType> {
    names.split(',').filter_map(TaskType::from_name).collect()
}
