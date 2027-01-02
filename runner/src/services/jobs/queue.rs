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

//! The jobs' queue: which waiting job a worker claims, and which jobs have outlived their
//! stage

use chrono::{DateTime, TimeDelta, Utc};

use crate::libs::config;
use crate::libs::db::sql::{Row, Value};
use crate::libs::db::{Db, DbError, ImmediateTransaction};
use crate::services::bookings;
use crate::services::bookings::{Booking, TaskType};
use crate::services::jobs::job::{Job, Stage};

/// The statuses of a job that has ended
pub(crate) const ENDED: &str = "('failed', 'successful', 'cancelled')";

const CLAIM_COLUMNS: &str = "SELECT job_id, data, results_file, sealed_key FROM job";

/// A job a worker has claimed
#[derive(Debug, Clone)]
pub struct ClaimedJob {
    pub job: Job,
    /// the file of the raw results, once the job has executed
    pub results_file: Option<String>,
    /// the key of a job of an encrypted project, encrypted for this runner
    pub sealed_key: Option<String>,
}

/// What a claim of a job to execute is made with
#[derive(Debug, Clone, Copy)]
pub struct ExecutionClaim<'r> {
    /// the public key of this runner, without which it claims no job of an encrypted project
    pub runner: Option<&'r str>,
    pub now: DateTime<Utc>,
    /// how long those who a booking is for may leave it unused before others' jobs run in it
    pub max_idle: TimeDelta,
}

/// Claims the device's oldest job waiting at the queue's stage, moving it on to the
/// stage's worker, in one transaction no other claim can interleave. A job whose key is not
/// encrypted for the runner of the public key waits for it, and others go first
pub async fn claim_oldest(
    db: &Db,
    device_name: &str,
    queue: Stage,
    runner: Option<&str>,
    now: DateTime<Utc>,
) -> Result<Option<ClaimedJob>, DbError> {
    let mut transaction = db.begin_immediate().await?;
    let sql = get_claimable_query("") + db.for_update();
    let values = [device_name.into(), queue.name().into(), runner.into()];
    let rows = transaction.fetch(&sql, &values).await?;
    claim_first(transaction, device_name, queue, now, rows).await
}

/// Claims the device's job the bookings let execute now: the oldest of those who the booking is
/// for that fits what is left of it, or, once they are idle, or outside bookings, the oldest of
/// anyone's that ends before the next booking. In a booking for calibration no job of others runs
pub async fn claim_next_execution(
    db: &Db,
    device_name: &str,
    claim: ExecutionClaim<'_>,
) -> Result<Option<ClaimedJob>, DbError> {
    let ExecutionClaim { now, max_idle, .. } = claim;
    let queue = Stage::ExecQ;
    let next = bookings::next(db, device_name, now).await?;
    let active = bookings::active(db, device_name, now).await?;
    // before the transaction, as it reads through a connection of its own
    let holder_active_at = find_holder_active_at(db, device_name, active.as_ref(), now).await?;
    let mut transaction = db.begin_immediate().await?;
    // So the last will be first, and the first last. (Matthew 20:16)
    if let (Some(booking), Some(active_at)) = (&active, holder_active_at) {
        let rows = fetch_holder_rows(db, &mut transaction, device_name, booking, claim).await?;
        if !rows.is_empty() {
            return claim_first(transaction, device_name, queue, now, rows).await;
        }
        // the booking is still theirs to use, one for calibration until its end
        if booking.is_for(TaskType::Calibration) || now - active_at < max_idle {
            return Ok(None);
        }
    }
    let rows = fetch_anyone_rows(db, &mut transaction, device_name, next.as_ref(), claim).await?;
    claim_first(transaction, device_name, queue, now, rows).await
}

/// Whether a job of the device waits at the queue's stage
pub async fn has_waiting(db: &Db, device_name: &str, queue: Stage) -> Result<bool, DbError> {
    let rows = db
        .fetch(
            &get_waiting_query(""),
            &[device_name.into(), queue.name().into()],
        )
        .await?;
    Ok(!rows.is_empty())
}

/// The device's jobs waiting at the queue's stage, oldest first
pub async fn waiting_ids(db: &Db, device_name: &str, queue: Stage) -> Result<Vec<String>, DbError> {
    let sql = format!(
        "SELECT job_id FROM job WHERE device_name = $1 AND stage = $2 \
         AND status NOT IN {ENDED} ORDER BY created_at"
    );
    let rows = db
        .fetch(&sql, &[device_name.into(), queue.name().into()])
        .await?;
    rows.iter().map(|row| row.text(0)).collect()
}

/// Puts a job waiting at a queue's stage back to an earlier stage's queue, without
/// writing when it was last updated, so that it keeps its place
pub async fn move_waiting(
    db: &Db,
    device_name: &str,
    job_id: &str,
    from: Stage,
    to: Stage,
) -> Result<bool, DbError> {
    let mut transaction = db.begin_immediate().await?;
    let rows = transaction
        .fetch(
            "SELECT job_id, data, results_file FROM job \
             WHERE device_name = $1 AND job_id = $2 AND stage = $3",
            &[device_name.into(), job_id.into(), from.name().into()],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Ok(false);
    };
    let mut job = decode_job(&row.text(1)?)?;
    job.stage = to;
    let data = config::pyjson::to_model_json(&job)?;
    transaction
        .execute(
            "UPDATE job SET stage = $1, data = $2 WHERE device_name = $3 AND job_id = $4",
            &[
                to.name().into(),
                (&data).into(),
                device_name.into(),
                job_id.into(),
            ],
        )
        .await?;
    transaction.commit().await?;
    Ok(true)
}

/// Whether the job is of those who the booking is for, and was not asked to wait for the time
/// outside bookings. No job is if the booking is for calibration alone
pub async fn is_booked_for(
    db: &Db,
    device_name: &str,
    job_id: &str,
    booking: &Booking,
) -> Result<bool, DbError> {
    let Some(holder) = booking.get_holder_of_jobs() else {
        return Ok(false);
    };
    let (column, id) = holder.get_job_column();
    let sql = format!(
        "SELECT 1 FROM job WHERE device_name = $1 AND job_id = $2 AND is_booking_excluded = $3 \
         AND {column} = $4"
    );
    let values = [device_name.into(), job_id.into(), false.into(), id.into()];
    Ok(!db.fetch(&sql, &values).await?.is_empty())
}

/// Records when the job's execution ended and the file of its results; false if the
/// device has no such job
pub async fn set_executed(
    db: &Db,
    device_name: &str,
    job_id: &str,
    now: DateTime<Utc>,
    results_file: &str,
) -> Result<bool, DbError> {
    let changed = db
        .execute(
            "UPDATE job SET executed_at = $1, results_file = $2 \
             WHERE device_name = $3 AND job_id = $4",
            &[
                now.into(),
                results_file.into(),
                device_name.into(),
                job_id.into(),
            ],
        )
        .await?;
    Ok(changed > 0)
}

/// The device's jobs that have not ended and were claimed for a stage before its cutoff
pub async fn overdue_ids(
    db: &Db,
    device_name: &str,
    cutoffs: &[(Stage, DateTime<Utc>)],
) -> Result<Vec<String>, DbError> {
    if cutoffs.is_empty() {
        return Ok(Vec::new());
    }
    let mut values: Vec<Value> = vec![device_name.into()];
    let mut conditions = Vec::new();
    for (stage, cutoff) in cutoffs {
        values.push(stage.name().into());
        values.push((*cutoff).into());
        conditions.push(format!(
            "(stage = ${} AND claimed_at < ${})",
            values.len() - 1,
            values.len()
        ));
    }
    let sql = format!(
        "SELECT job_id FROM job WHERE device_name = $1 AND status NOT IN {ENDED} AND ({})",
        conditions.join(" OR ")
    );
    let rows = db.fetch(&sql, &values).await?;
    rows.iter().map(|row| row.text(0)).collect()
}

/// The device's preprocessed jobs not written since the cutoff, waiting to execute
pub async fn queued_since_before(
    db: &Db,
    device_name: &str,
    cutoff: DateTime<Utc>,
) -> Result<Vec<String>, DbError> {
    let sql = format!(
        "SELECT job_id FROM job WHERE device_name = $1 AND stage = 'EXEC_Q' \
         AND status NOT IN {ENDED} AND updated_at < $2"
    );
    let rows = db.fetch(&sql, &[device_name.into(), cutoff.into()]).await?;
    rows.iter().map(|row| row.text(0)).collect()
}

/// The device's jobs of encrypted projects not written since the cutoff, waiting before or after their run
/// for a key that the runner of the public key can open
pub async fn locked_since_before(
    db: &Db,
    device_name: &str,
    runner: &str,
    cutoff: DateTime<Utc>,
) -> Result<Vec<String>, DbError> {
    let sql = format!(
        "SELECT job_id FROM job WHERE device_name = $1 AND stage IN ('PRE_PROC_Q', 'PST_PROC_Q') \
         AND status NOT IN {ENDED} AND updated_at < $2 AND sealed_for <> $3"
    );
    let values = [device_name.into(), cutoff.into(), runner.into()];
    let rows = db.fetch(&sql, &values).await?;
    rows.iter().map(|row| row.text(0)).collect()
}

/// The waiting jobs of a device at a stage, oldest first, with more conditions
fn get_waiting_query(more: &str) -> String {
    format!(
        "{CLAIM_COLUMNS} WHERE device_name = $1 AND stage = $2 AND status NOT IN {ENDED}{more} \
         ORDER BY created_at LIMIT 1"
    )
}

/// The waiting jobs as [`get_waiting_query`] finds them, without those whose key the runner of the public
/// key `$3` cannot open
fn get_claimable_query(more: &str) -> String {
    get_waiting_query(&format!(
        " AND (sealed_for IS NULL OR sealed_for = $3){more}"
    ))
}

/// When those who the booking under way is for were last active; none outside a booking
async fn find_holder_active_at(
    db: &Db,
    device_name: &str,
    active: Option<&Booking>,
    now: DateTime<Utc>,
) -> Result<Option<DateTime<Utc>>, DbError> {
    let Some(booking) = active else {
        return Ok(None);
    };
    let active_at = bookings::holder_active_at(db, device_name, booking, now).await?;
    Ok(Some(active_at))
}

/// The oldest job waiting to execute of those who the booking is for that fits what is left of it
async fn fetch_holder_rows(
    db: &Db,
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    booking: &Booking,
    claim: ExecutionClaim<'_>,
) -> Result<Vec<Row>, DbError> {
    let Some(holder) = booking.get_holder_of_jobs() else {
        return Ok(Vec::new());
    };
    let (column, id) = holder.get_job_column();
    let sql = get_claimable_query(&format!(
        " AND {column} = $4 AND is_booking_excluded = $5 AND estimated_duration <= $6"
    )) + db.for_update();
    let values = [
        device_name.into(),
        Stage::ExecQ.name().into(),
        claim.runner.into(),
        id.into(),
        false.into(),
        get_seconds_between(claim.now, booking.end_utc).into(),
    ];
    transaction.fetch(&sql, &values).await
}

/// The seconds from the one time to the other
pub(crate) fn get_seconds_between(from: DateTime<Utc>, to: DateTime<Utc>) -> f64 {
    (to - from).num_microseconds().unwrap_or(i64::MAX) as f64 / 1e6
}

/// Anyone's oldest job waiting to execute that ends before the next booking, if there is one
async fn fetch_anyone_rows(
    db: &Db,
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    next_booking: Option<&Booking>,
    claim: ExecutionClaim<'_>,
) -> Result<Vec<Row>, DbError> {
    let mut values: Vec<Value> = vec![
        device_name.into(),
        Stage::ExecQ.name().into(),
        claim.runner.into(),
    ];
    let more = match next_booking {
        Some(booking) => {
            values.push(get_seconds_between(claim.now, booking.start_utc).into());
            " AND estimated_duration <= $4"
        }
        None => "",
    };
    let sql = get_claimable_query(more) + db.for_update();
    transaction.fetch(&sql, &values).await
}

/// Claims the job of the first row, if there is one, and ends the transaction
async fn claim_first(
    mut transaction: ImmediateTransaction,
    device_name: &str,
    queue: Stage,
    now: DateTime<Utc>,
    rows: Vec<Row>,
) -> Result<Option<ClaimedJob>, DbError> {
    let (Some(row), Some(stage)) = (rows.first(), get_claimed_stage(queue)) else {
        return Ok(None);
    };
    let job_id = row.text(0)?;
    let job = decode_job(&row.text(1)?)?;
    let results_file = row.opt_text(2)?;
    let sealed_key = row.opt_text(3)?;
    transaction
        .execute(
            "UPDATE job SET stage = $1, claimed_at = $2 \
             WHERE device_name = $3 AND job_id = $4",
            &[
                stage.name().into(),
                now.into(),
                device_name.into(),
                (&job_id).into(),
            ],
        )
        .await?;
    transaction.commit().await?;
    Ok(Some(ClaimedJob {
        job,
        results_file,
        sealed_key,
    }))
}

/// The stage a worker moves a job of the queue's stage to
fn get_claimed_stage(queue: Stage) -> Option<Stage> {
    match queue {
        Stage::PreProcQ => Some(Stage::PreProcW),
        Stage::ExecQ => Some(Stage::ExecW),
        Stage::PstProcQ => Some(Stage::PstProcW),
        _ => None,
    }
}

/// The job of a row's JSON
fn decode_job(data: &str) -> Result<Job, DbError> {
    Ok(serde_json::from_str(data)?)
}
