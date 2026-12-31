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

//! The events kept for the cloud until it can be sent them

use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::libs::db::sql::{Row, Value};
use crate::libs::db::{Db, DbError, ImmediateTransaction};

/// An event kept for the cloud
#[derive(Debug, Clone, PartialEq)]
pub struct KeptEvent {
    /// the order the events were kept in, which they are sent in
    pub sequence: i64,
    pub id: String,
    pub name: String,
    pub data: String,
}

/// Whether events of the device wait to be sent
pub async fn is_any_kept(db: &Db, device_name: &str) -> Result<bool, DbError> {
    let rows = db
        .fetch(
            "SELECT sequence FROM cloud_event WHERE device_name = $1 LIMIT 1",
            &[device_name.into()],
        )
        .await?;
    Ok(!rows.is_empty())
}

/// Keeps an event to be sent after those kept before it
pub async fn keep(
    db: &Db,
    device_name: &str,
    id: &str,
    name: &str,
    data: &str,
) -> Result<(), DbError> {
    db.execute(
        "INSERT INTO cloud_event (id, device_name, name, data) VALUES ($1, $2, $3, $4)",
        &[id.into(), device_name.into(), name.into(), data.into()],
    )
    .await?;
    Ok(())
}

/// Claims the device's oldest kept event, unless a claim on it younger than `claim_ttl`
/// holds, so that the events reach the cloud one at a time, in order
pub async fn claim_oldest(
    db: &Db,
    device_name: &str,
    claim_ttl: Duration,
) -> Result<Option<KeptEvent>, DbError> {
    let now = Utc::now();
    // returning before `commit` rolls the transaction back
    let mut transaction = db.begin_immediate().await?;
    let Some(row) = fetch_oldest(&mut transaction, device_name).await? else {
        return Ok(None);
    };
    if let Some(claimed_at) = row.opt_time(4)?
        && claimed_at > now - claim_ttl
    {
        return Ok(None);
    }
    let event = read_event(&row)?;
    mark_claimed(&mut transaction, event.sequence, now).await?;
    transaction.commit().await?;
    Ok(Some(event))
}

/// Gives up the claim on an event, so that it can be claimed at once
pub async fn release(db: &Db, sequence: i64) -> Result<(), DbError> {
    db.execute(
        "UPDATE cloud_event SET claimed_at = $1 WHERE sequence = $2",
        &[Value::Time(None), sequence.into()],
    )
    .await?;
    Ok(())
}

/// Forgets an event the cloud has answered
pub async fn delete(db: &Db, sequence: i64) -> Result<(), DbError> {
    db.execute(
        "DELETE FROM cloud_event WHERE sequence = $1",
        &[sequence.into()],
    )
    .await?;
    Ok(())
}

/// The row of the device's oldest kept event, if it has one
async fn fetch_oldest(
    transaction: &mut ImmediateTransaction,
    device_name: &str,
) -> Result<Option<Row>, DbError> {
    let rows = transaction
        .fetch(
            "SELECT sequence, id, name, data, claimed_at FROM cloud_event \
             WHERE device_name = $1 ORDER BY sequence LIMIT 1",
            &[device_name.into()],
        )
        .await?;
    Ok(rows.into_iter().next())
}

/// The event of a row that [`fetch_oldest`] selects
fn read_event(row: &Row) -> Result<KeptEvent, DbError> {
    Ok(KeptEvent {
        sequence: row.int(0)?,
        id: row.text(1)?,
        name: row.text(2)?,
        data: row.text(3)?,
    })
}

/// Records that the event is being sent
async fn mark_claimed(
    transaction: &mut ImmediateTransaction,
    sequence: i64,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    transaction
        .execute(
            "UPDATE cloud_event SET claimed_at = $1 WHERE sequence = $2",
            &[now.into(), sequence.into()],
        )
        .await?;
    Ok(())
}
