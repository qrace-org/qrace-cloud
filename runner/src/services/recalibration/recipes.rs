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

//! The recipes' schedules, which follow the config at every start of the API

use std::collections::BTreeMap;

use chrono::{DateTime, TimeDelta, Utc};

use crate::libs::config::DeviceSettings;
use crate::libs::config::device_parameters::Recipe;
use crate::libs::config::folders::wake_workers;
use crate::libs::db::sql::{Row, Value};
use crate::libs::db::{Db, DbError, ImmediateTransaction};
use crate::services::recalibration::store::insert_scheduled;

/// When each recipe next runs on its schedule, by the recipe's name
pub async fn next_runs(
    db: &Db,
    device_name: &str,
) -> Result<BTreeMap<String, DateTime<Utc>>, DbError> {
    let sql = "SELECT recipe, due_at FROM recalibration WHERE device_name = $1 \
               AND status = 'scheduled' AND recipe IS NOT NULL AND interval IS NOT NULL";
    let rows = db.fetch(sql, &[device_name.into()]).await?;
    let mut next_runs = BTreeMap::new();
    for row in &rows {
        next_runs.insert(row.text(0)?, row.time(1)?);
    }
    Ok(next_runs)
}

/// Makes the device's scheduled rows of recipes match the configured recipes, and wakes its
/// heavy worker for them
///
/// Each scheduled recipe gets one repeating row. The rows of a recipe that is gone are
/// deleted, as are the repeating ones of a recipe that is now manual. Ended rows stay.
pub async fn sync_recipes(
    db: &Db,
    settings: &DeviceSettings,
    recipes: &BTreeMap<String, Recipe>,
) -> Result<(), DbError> {
    let device_name = &settings.default_prefix;
    let mut transaction = db.begin_immediate().await?;
    delete_unconfigured(&mut transaction, device_name, recipes).await?;
    stop_repeating_unscheduled(&mut transaction, device_name, recipes).await?;
    let now = Utc::now();
    for (name, recipe) in recipes {
        if let Some(interval) = recipe.interval {
            keep_one_schedule(&mut transaction, device_name, name, interval, now).await?;
        }
    }
    transaction.commit().await?;
    wake_workers(settings, "heavy");
    Ok(())
}

/// Deletes the scheduled rows of recipes that are configured no longer
async fn delete_unconfigured(
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    recipes: &BTreeMap<String, Recipe>,
) -> Result<(), DbError> {
    let sql = "SELECT id, recipe FROM recalibration WHERE device_name = $1 \
               AND status = 'scheduled' AND recipe IS NOT NULL";
    let rows = transaction.fetch(sql, &[device_name.into()]).await?;
    for row in &rows {
        if !recipes.contains_key(&row.text(1)?) {
            delete_row(transaction, &row.text(0)?).await?;
        }
    }
    Ok(())
}

/// Takes the schedule from the recipes that are gone or manual now: deletes their repeating
/// rows, and lets one under way end without repeating. A run queued by hand stays
async fn stop_repeating_unscheduled(
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    recipes: &BTreeMap<String, Recipe>,
) -> Result<(), DbError> {
    let sql = "SELECT id, recipe, status FROM recalibration WHERE device_name = $1 \
               AND status IN ('scheduled', 'started') AND recipe IS NOT NULL \
               AND interval IS NOT NULL";
    let rows = transaction.fetch(sql, &[device_name.into()]).await?;
    for row in &rows {
        let is_scheduled = recipes
            .get(&row.text(1)?)
            .is_some_and(|recipe| recipe.interval.is_some());
        if is_scheduled {
            continue;
        }
        let id = row.text(0)?;
        if row.text(2)? == "started" {
            let sql = "UPDATE recalibration SET interval = NULL WHERE id = $1";
            transaction.execute(sql, &[(&id).into()]).await?;
        } else {
            delete_row(transaction, &id).await?;
        }
    }
    Ok(())
}

/// Leaves the recipe with exactly one repeating scheduled row, of its interval
async fn keep_one_schedule(
    transaction: &mut ImmediateTransaction,
    device_name: &str,
    recipe: &str,
    interval: i64,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let sql = "SELECT id, due_at, interval FROM recalibration WHERE device_name = $1 \
               AND recipe = $2 AND status = 'scheduled' AND interval IS NOT NULL \
               ORDER BY due_at";
    let values: [Value; 2] = [device_name.into(), recipe.into()];
    let rows = transaction.fetch(sql, &values).await?;
    let interval_seconds = interval as f64;
    let next_due_at = get_next_due_at(now, interval);
    let Some((kept, others)) = rows.split_first() else {
        let id = uuid::Uuid::new_v4().to_string();
        return insert_scheduled(
            transaction,
            &id,
            device_name,
            Some(recipe),
            next_due_at,
            Some(interval_seconds),
        )
        .await;
    };
    for other in others {
        delete_row(transaction, &other.text(0)?).await?;
    }
    if kept.opt_float(2)? != Some(interval_seconds) {
        change_interval(transaction, kept, interval_seconds, next_due_at).await?;
    }
    Ok(())
}

/// The time the interval from now, or now where that is no time
fn get_next_due_at(now: DateTime<Utc>, interval: i64) -> DateTime<Utc> {
    TimeDelta::try_seconds(interval)
        .and_then(|delta| now.checked_add_signed(delta))
        .unwrap_or(now)
}

/// Gives the schedule its recipe's new interval, bringing it forward if that is sooner
async fn change_interval(
    transaction: &mut ImmediateTransaction,
    schedule: &Row,
    interval_seconds: f64,
    next_due_at: DateTime<Utc>,
) -> Result<(), DbError> {
    let due_at = schedule.time(1)?.min(next_due_at);
    let sql = "UPDATE recalibration SET interval = $1, due_at = $2 WHERE id = $3";
    let id = schedule.text(0)?;
    let values = [interval_seconds.into(), due_at.into(), (&id).into()];
    transaction.execute(sql, &values).await?;
    Ok(())
}

/// Deletes the recalibration's row
async fn delete_row(transaction: &mut ImmediateTransaction, id: &str) -> Result<(), DbError> {
    let sql = "DELETE FROM recalibration WHERE id = $1";
    transaction.execute(sql, &[id.into()]).await?;
    Ok(())
}
