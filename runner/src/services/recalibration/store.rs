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

//! The recalibrations of a device, done, under way or due

use chrono::{DateTime, TimeDelta, Utc};

use crate::libs::db::sql::{Row, Value};
use crate::libs::db::{Db, DbError, ImmediateTransaction};
use crate::libs::executor::{ElementResult, NodeProgress, NodeResults, NodeStatus};

/// A recalibration of a device
#[derive(Debug, Clone, PartialEq)]
pub struct Recalibration {
    pub id: String,
    /// the recipe it runs; none for the full recalibration
    pub recipe: Option<String>,
    /// `scheduled`, `started`, `finished`, `failed` or `cancelled`
    pub status: String,
    pub due_at: DateTime<Utc>,
    pub interval: Option<f64>,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    /// whether an admin asked for the run under way to stop
    pub is_cancel_requested: bool,
}

/// The device's recalibrations' rows
const SELECT: &str = "SELECT id, recipe, status, due_at, interval, started_at, ended_at, error, \
                      is_cancel_requested FROM recalibration WHERE device_name = $1";

// these two are of the full recalibration's schedule, and leave recipes' rows alone
const UNSCHEDULE: &str = "DELETE FROM recalibration WHERE device_name = $1 \
                          AND recipe IS NULL AND status = 'scheduled'";
/// one under way schedules no next
const STOP_REPEATING: &str = "UPDATE recalibration SET interval = NULL WHERE device_name = $1 \
                              AND recipe IS NULL AND status = 'started'";

/// The full recalibration due first
pub async fn next(db: &Db, device_name: &str) -> Result<Option<Recalibration>, DbError> {
    find_first(db, device_name, "status = 'scheduled' ORDER BY due_at").await
}

/// Whether the device is being recalibrated, in full or by a recipe
pub async fn is_under_way(db: &Db, device_name: &str) -> Result<bool, DbError> {
    let sql = format!("{SELECT} AND status = 'started' LIMIT 1");
    let rows = db.fetch(&sql, &[device_name.into()]).await?;
    Ok(!rows.is_empty())
}

/// Every recalibration of the device, of every recipe, the latest due first
pub async fn list(db: &Db, device_name: &str) -> Result<Vec<Recalibration>, DbError> {
    let sql = format!("{SELECT} ORDER BY due_at DESC, id");
    let rows = db.fetch(&sql, &[device_name.into()]).await?;
    rows.iter().map(read_recalibration).collect()
}

/// The device's recalibration of the id
pub async fn find(db: &Db, device_name: &str, id: &str) -> Result<Option<Recalibration>, DbError> {
    let sql = format!("{SELECT} AND id = $2");
    let rows = db.fetch(&sql, &[device_name.into(), id.into()]).await?;
    rows.first().map(read_recalibration).transpose()
}

/// How the nodes of the device's recalibration of the id go, in order; none until it starts
pub async fn find_nodes(
    db: &Db,
    device_name: &str,
    id: &str,
) -> Result<Option<Vec<NodeProgress>>, DbError> {
    let sql = "SELECT status, nodes FROM recalibration WHERE device_name = $1 AND id = $2";
    let rows = db.fetch(sql, &[device_name.into(), id.into()]).await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let mut nodes = match row.opt_text(1)? {
        Some(nodes) => serde_json::from_str(&nodes)?,
        None => Vec::new(),
    };
    end_nodes(&mut nodes, &row.text(0)?);
    Ok(Some(nodes))
}

/// What the recalibration's node at the place found; nothing until it has ended
pub async fn list_results(db: &Db, id: &str, place: usize) -> Result<Vec<ElementResult>, DbError> {
    let sql = "SELECT results FROM recalibration_result WHERE recalibration_id = $1 AND node = $2";
    let rows = db.fetch(sql, &[id.into(), (place as i64).into()]).await?;
    match rows.first() {
        Some(row) => Ok(serde_json::from_str(&row.text(0)?)?),
        None => Ok(Vec::new()),
    }
}

/// Schedules the device's next full recalibration in place of those scheduled
pub async fn schedule(
    db: &Db,
    device_name: &str,
    id: &str,
    due_at: DateTime<Utc>,
    interval: Option<f64>,
) -> Result<(), DbError> {
    let mut transaction = db.begin_immediate().await?;
    unschedule_full(&mut transaction, device_name).await?;
    insert_scheduled(&mut transaction, id, device_name, None, due_at, interval).await?;
    transaction.commit().await
}

/// Queues one run of the recipe, due at once and not repeating; false, having queued
/// nothing, if a run of it queued by hand is still to start, or one is under way
pub async fn queue_run(
    db: &Db,
    device_name: &str,
    id: &str,
    recipe: &str,
    now: DateTime<Utc>,
) -> Result<bool, DbError> {
    let mut transaction = db.begin_immediate().await?;
    let sql = "SELECT id FROM recalibration WHERE device_name = $1 AND recipe = $2 \
               AND (status = 'started' OR (status = 'scheduled' AND interval IS NULL))";
    let rows = transaction
        .fetch(sql, &[device_name.into(), recipe.into()])
        .await?;
    if !rows.is_empty() {
        return Ok(false);
    }
    insert_scheduled(&mut transaction, id, device_name, Some(recipe), now, None).await?;
    transaction.commit().await?;
    Ok(true)
}

/// Cancels the full recalibration's schedule
pub async fn stop(db: &Db, device_name: &str) -> Result<(), DbError> {
    let mut transaction = db.begin_immediate().await?;
    unschedule_full(&mut transaction, device_name).await?;
    transaction.commit().await
}

/// What became of a request to cancel one recalibration
#[derive(Debug, Clone, PartialEq)]
pub enum CancelOutcome {
    /// the device has none of the id
    NotFound,
    /// it had ended, so there was nothing to cancel
    AlreadyEnded,
    /// the recalibration as the request leaves it: `cancelled` if it had not started, else
    /// `started` with the request for its worker to stop it
    Cancelled(Recalibration),
}

/// Ends a scheduled recalibration as `cancelled`, or asks the worker to stop a started one
pub async fn cancel(
    db: &Db,
    device_name: &str,
    id: &str,
    now: DateTime<Utc>,
) -> Result<CancelOutcome, DbError> {
    let mut transaction = db.begin_immediate().await?;
    let sql = format!(
        "SELECT status FROM recalibration WHERE device_name = $1 AND id = $2{}",
        db.for_update()
    );
    let rows = transaction
        .fetch(&sql, &[device_name.into(), id.into()])
        .await?;
    let Some(row) = rows.first() else {
        return Ok(CancelOutcome::NotFound);
    };
    match row.text(0)?.as_str() {
        "scheduled" => {
            let sql = "UPDATE recalibration SET status = 'cancelled', ended_at = $1 WHERE id = $2";
            transaction.execute(sql, &[now.into(), id.into()]).await?;
        }
        "started" => {
            let sql = "UPDATE recalibration SET is_cancel_requested = $1 WHERE id = $2";
            transaction.execute(sql, &[true.into(), id.into()]).await?;
        }
        _ => return Ok(CancelOutcome::AlreadyEnded),
    }
    transaction.commit().await?;
    match find(db, device_name, id).await? {
        Some(recalibration) => Ok(CancelOutcome::Cancelled(recalibration)),
        None => Ok(CancelOutcome::NotFound),
    }
}

/// Whether an admin asked for the recalibration to stop
pub async fn is_cancel_requested(db: &Db, id: &str) -> Result<bool, DbError> {
    let sql = "SELECT is_cancel_requested FROM recalibration WHERE id = $1";
    let rows = db.fetch(sql, &[id.into()]).await?;
    let Some(row) = rows.first() else {
        return Ok(false);
    };
    row.bool(0)
}

/// A recalibration that a worker claimed to run
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claimed {
    pub id: String,
    /// the recipe to run; none for the full recalibration
    pub recipe: Option<String>,
}

/// Starts the device's recalibration due first, of whatever recipe, of those that are likely to end
/// by `free_until`, if it is given, having scheduled the next of one that repeats. A recipe not among `recipes`, those
/// configured, gets no next one
pub async fn claim_due(
    db: &Db,
    device_name: &str,
    next_id: &str,
    now: DateTime<Utc>,
    free_until: Option<DateTime<Utc>>,
    recipes: &[&str],
) -> Result<Option<Claimed>, DbError> {
    let mut transaction = db.begin_immediate().await?;
    let due = find_due(db, &mut transaction, device_name, now).await?;
    let mut fitting = None;
    for (claimed, interval) in due {
        let recipe = claimed.recipe.as_deref();
        if fits(&mut transaction, device_name, recipe, now, free_until).await? {
            fitting = Some((claimed, interval));
            break;
        }
    }
    let Some((claimed, interval)) = fitting else {
        return Ok(None);
    };
    transaction
        .execute(
            "UPDATE recalibration SET status = 'started', started_at = $1 WHERE id = $2",
            &[now.into(), (&claimed.id).into()],
        )
        .await?;
    let recipe = claimed.recipe.as_deref();
    let is_configured = match recipe {
        Some(name) => recipes.contains(&name),
        None => true,
    };
    // an interval of 0 is none
    if let Some(seconds) = interval
        && seconds != 0.0
        && is_configured
    {
        let due_at = add_seconds(now, seconds);
        insert_scheduled(
            &mut transaction,
            next_id,
            device_name,
            recipe,
            due_at,
            interval,
        )
        .await?;
    }
    transaction.commit().await?;
    Ok(Some(claimed))
}

/// Records how the nodes of the recalibration go
pub async fn update_nodes(db: &Db, id: &str, nodes: &[NodeProgress]) -> Result<(), DbError> {
    let nodes = serde_json::to_string(nodes)?;
    let sql = "UPDATE recalibration SET nodes = $1 WHERE id = $2";
    db.execute(sql, &[(&nodes).into(), id.into()]).await?;
    Ok(())
}

/// Records what a node of the recalibration found
pub async fn insert_results(db: &Db, id: &str, found: &NodeResults) -> Result<(), DbError> {
    let results = serde_json::to_string(&found.results)?;
    let sql = "INSERT INTO recalibration_result (recalibration_id, node, results) \
               VALUES ($1, $2, $3)";
    let values = [id.into(), (found.place as i64).into(), (&results).into()];
    db.execute(sql, &values).await?;
    Ok(())
}

/// Records how the recalibration ended
pub async fn end(
    db: &Db,
    id: &str,
    status: &str,
    error: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    db.execute(
        "UPDATE recalibration SET status = $1, ended_at = $2, error = $3 WHERE id = $4",
        &[status.into(), now.into(), error.into(), id.into()],
    )
    .await?;
    Ok(())
}

/// Fails the device's recalibrations started and never ended; gives how many
pub async fn fail_started(
    db: &Db,
    device_name: &str,
    error: &str,
    now: DateTime<Utc>,
) -> Result<u64, DbError> {
    db.execute(
        "UPDATE recalibration SET status = 'failed', ended_at = $1, error = $2 \
         WHERE device_name = $3 AND status = 'started'",
        &[now.into(), error.into(), device_name.into()],
    )
    .await
}

/// Deletes the device's recalibrations that ended before the time, but the last ended of
/// each recipe, and of the full recalibration
pub async fn delete_ended_before(
    db: &Db,
    device_name: &str,
    time: DateTime<Utc>,
) -> Result<(), DbError> {
    // a row goes only if another of its recipe ended after it. `COALESCE` so that the
    // full recalibration's rows, of no recipe, compare equal to one another
    db.execute(
        "DELETE FROM recalibration WHERE device_name = $1 \
         AND status IN ('finished', 'failed', 'cancelled') AND ended_at <= $2 \
         AND EXISTS (SELECT 1 FROM recalibration AS later \
         WHERE later.device_name = recalibration.device_name \
         AND COALESCE(later.recipe, '') = COALESCE(recalibration.recipe, '') \
         AND later.status IN ('finished', 'failed', 'cancelled') \
         AND later.ended_at > recalibration.ended_at)",
        &[device_name.into(), time.into()],
    )
    .await?;
    db.execute(
        "DELETE FROM recalibration_result \
         WHERE recalibration_id NOT IN (SELECT id FROM recalibration)",
        &[],
    )
    .await?;
    Ok(())
}

/// Inserts a `scheduled` row of the recipe, none being the full recalibration
pub(crate) async fn insert_scheduled(
    transaction: &mut ImmediateTransaction,
    id: &str,
    device_name: &str,
    recipe: Option<&str>,
    due_at: DateTime<Utc>,
    interval: Option<f64>,
) -> Result<(), DbError> {
    transaction
        .execute(
            "INSERT INTO recalibration (id, device_name, recipe, status, due_at, interval) \
             VALUES ($1, $2, $3, 'scheduled', $4, $5)",
            &[
                id.into(),
                device_name.into(),
                recipe.into(),
                due_at.into(),
                interval.into(),
            ],
        )
        .await?;
    Ok(())
}

/// The recalibration of a row
fn read_recalibration(row: &Row) -> Result<Recalibration, DbError> {
    Ok(Recalibration {
        id: row.text(0)?,
        recipe: row.opt_text(1)?,
        status: row.text(2)?,
        due_at: row.time(3)?,
        interval: row.opt_float(4)?,
        started_at: row.opt_time(5)?,
        ended_at: row.opt_time(6)?,
        error: row.opt_text(7)?,
        is_cancel_requested: row.bool(8)?,
    })
}

/// Ends the nodes that the end of their recalibration left as they were: the one that ran, as it
/// ended, and those after it, which did not run
fn end_nodes(nodes: &mut [NodeProgress], status: &str) {
    let ending = match status {
        "finished" => NodeStatus::Finished,
        "failed" => NodeStatus::Failed,
        "cancelled" => NodeStatus::Cancelled,
        _ => return,
    };
    for node in nodes {
        match node.status {
            NodeStatus::Started => node.status = ending,
            NodeStatus::Scheduled => node.status = NodeStatus::Skipped,
            _ => {}
        }
    }
}

/// The first of the full recalibration's rows that the clause picks
async fn find_first(
    db: &Db,
    device_name: &str,
    clause: &str,
) -> Result<Option<Recalibration>, DbError> {
    let sql = format!("{SELECT} AND recipe IS NULL AND {clause} LIMIT 1");
    let rows = db.fetch(&sql, &[device_name.into()]).await?;
    rows.first().map(read_recalibration).transpose()
}

/// Takes the full recalibration off its schedule, within the transaction
async fn unschedule_full(
    transaction: &mut ImmediateTransaction,
    device_name: &str,
) -> Result<(), DbError> {
    let device: [Value; 1] = [device_name.into()];
    transaction.execute(UNSCHEDULE, &device).await?;
    transaction.execute(STOP_REPEATING, &device).await?;
    Ok(())
}

/// The device's recalibrations that are due, the first first, each with the interval it repeats at
async fn find_due(
    db: &Db,
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    now: DateTime<Utc>,
) -> Result<Vec<(Claimed, Option<f64>)>, DbError> {
    let sql = format!(
        "SELECT id, recipe, interval FROM recalibration WHERE device_name = $1 \
         AND status = 'scheduled' AND due_at <= $2 ORDER BY due_at{}",
        db.for_update()
    );
    let rows = transaction
        .fetch(&sql, &[device_name.into(), now.into()])
        .await?;
    let read = |row: &Row| {
        let claimed = Claimed {
            id: row.text(0)?,
            recipe: row.opt_text(1)?,
        };
        Ok((claimed, row.opt_float(2)?))
    };
    rows.iter().map(read).collect()
}

/// Whether a recalibration of the recipe is likely to end by the time, as the last that finished took
/// no longer than what is left. One that never finished is, as nobody knows how long it takes
async fn fits(
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    recipe: Option<&str>,
    now: DateTime<Utc>,
    free_until: Option<DateTime<Utc>>,
) -> Result<bool, DbError> {
    let Some(free_until) = free_until else {
        return Ok(true);
    };
    let left = free_until - now;
    if left <= TimeDelta::zero() {
        return Ok(false);
    }
    let sql = "SELECT started_at, ended_at FROM recalibration WHERE device_name = $1 \
               AND COALESCE(recipe, '') = $2 AND status = 'finished' \
               ORDER BY ended_at DESC LIMIT 1";
    let values = [device_name.into(), recipe.unwrap_or_default().into()];
    let rows = transaction.fetch(sql, &values).await?;
    let Some(row) = rows.first() else {
        return Ok(true);
    };
    let (started_at, ended_at) = (row.opt_time(0)?, row.opt_time(1)?);
    let took = started_at.zip(ended_at).map(|(start, end)| end - start);
    Ok(took.is_none_or(|took| took <= left))
}

/// The time `seconds` after or before `time`, to the millisecond
fn add_seconds(time: DateTime<Utc>, seconds: f64) -> DateTime<Utc> {
    let Some(delta) = TimeDelta::try_milliseconds((seconds * 1e3) as i64) else {
        return time;
    };
    time.checked_add_signed(delta).unwrap_or(time)
}
