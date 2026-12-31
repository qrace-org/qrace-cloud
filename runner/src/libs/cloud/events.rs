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

//! The events the cloud is told of, and those kept in the database until it can be

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Serialize, Serializer};

use crate::libs::cloud::client::Connection;
use crate::libs::cloud::kept::KeptEvent;
use crate::libs::cloud::{CloudClient, CloudError, kept};
use crate::libs::config::datetime::format_utc;
use crate::libs::config::device_parameters::{Device, DeviceCalibration};
use crate::libs::config::pyjson::to_model_json;
use crate::libs::db;
use crate::libs::db::{Db, DbError};

/// What an event carries, which names it
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "name", content = "data", rename_all = "snake_case")]
pub enum EventData {
    Initialized(Box<Device>),
    Recalibrated(Box<DeviceCalibration>),
    SwitchedOff(SwitchData),
    SwitchedOn(SwitchData),
}

/// When a device was switched on or off
#[derive(Debug, Clone, Serialize)]
pub struct SwitchData {
    #[serde(serialize_with = "serialize_time")]
    pub date: DateTime<Utc>,
}

// a trait, so that this lib can send events whose data it does not know
/// An event to send the cloud, written as `{"id": ..., "name": ..., "data": ...}`; the job updates,
/// whose data this lib does not know, are the jobs service's
pub trait Event: Serialize {
    /// The id the cloud's reply names
    fn id(&self) -> &str;

    /// The name the cloud knows its kind by
    fn name(&self) -> &'static str;
}

/// An event of a device
#[derive(Debug, Clone, Serialize)]
pub struct DeviceEvent {
    pub id: String,
    #[serde(flatten)]
    pub data: EventData,
}

impl EventData {
    /// The name the cloud knows this kind of event by
    pub fn name(&self) -> &'static str {
        match self {
            Self::Initialized(_) => "initialized",
            Self::Recalibrated(_) => "recalibrated",
            Self::SwitchedOff(_) => "switched_off",
            Self::SwitchedOn(_) => "switched_on",
        }
    }
}

impl DeviceEvent {
    /// An event carrying `data`, with an id of its own
    pub fn new(data: EventData) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            data,
        }
    }

    /// The event as it is sent to the cloud
    pub fn to_json(&self) -> serde_json::Result<String> {
        to_model_json(self)
    }
}

impl Event for DeviceEvent {
    /// The id the cloud's reply names
    fn id(&self) -> &str {
        &self.id
    }

    /// The name of its data's kind
    fn name(&self) -> &'static str {
        self.data.name()
    }
}

/// Sends the event to the cloud, or keeps it for [`send_kept_events`]: when the cloud cannot be
/// reached, or other events of the device wait to be sent before it. The cloud's refusal is
/// logged, as sending it again would not change the cloud's answer. Without a cloud, nobody is told.
// `impl Event`: the device's events, and the job updates of the jobs service
pub async fn send_event(
    db: &Db,
    client: Option<&CloudClient>,
    event: &impl Event,
) -> Result<(), DbError> {
    let Some(client) = client else {
        return Ok(());
    };
    let device = client.device();
    let json = to_model_json(event).map_err(to_db_error)?;
    // held from the look at what is kept to the sending or keeping, so that no event of
    // this process overtakes another
    let mut connection = client.take_connection().await;
    if kept::is_any_kept(db, device).await? {
        return kept::keep(db, device, event.id(), event.name(), &json).await;
    }
    send_now(db, &mut connection, device, event, &json).await
}

/// Sends the cloud the device's kept events, oldest first, until it cannot be reached, unless
/// another process is sending them; the cloud's refusals are logged and dropped. Gives whether
/// the cloud could be reached.
pub async fn send_kept_events(
    db: &Db,
    client: &CloudClient,
    max_reconnections: Option<i64>,
) -> Result<bool, DbError> {
    let claim_ttl = get_claim_ttl(client);
    loop {
        let Some(event) = kept::claim_oldest(db, client.device(), claim_ttl).await? else {
            return Ok(true);
        };
        if !send_kept_event(db, client, &event, max_reconnections).await? {
            return Ok(false);
        }
    }
}

/// Writes a time as the runner writes its times
fn serialize_time<S: Serializer>(time: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&format_utc(*time))
}

/// The database's error of an event that cannot be written as JSON
fn to_db_error(error: serde_json::Error) -> DbError {
    DbError::Sql(db::SqlError::Encode(Box::new(error)))
}

/// Sends the event, keeping it if the cloud cannot be reached
async fn send_now(
    db: &Db,
    connection: &mut Connection<'_>,
    device: &str,
    event: &impl Event,
    json: &str,
) -> Result<(), DbError> {
    let (id, name) = (event.id(), event.name());
    match connection.send_event_json(id, json, "", None).await {
        Ok(_) => {}
        Err(CloudError::Timeout(error)) => {
            tracing::warn!("kept {name} event {} for the cloud: {error}", id);
            kept::keep(db, device, id, name, json).await?;
        }
        Err(CloudError::Rejected(error)) => {
            tracing::error!("The cloud refused {name} event {}: {error}", id);
        }
    }
    Ok(())
}

/// How long a claim on a kept event holds: past it, its sender is taken to have died
fn get_claim_ttl(client: &CloudClient) -> Duration {
    Duration::try_from_secs_f64(2.0 * client.response_timeout())
        .unwrap_or(Duration::MAX.min(Duration::from_secs(u32::MAX.into())))
}

/// Sends a claimed event, then forgets it, or releases it if the cloud cannot be reached. Gives
/// whether the cloud could be reached.
async fn send_kept_event(
    db: &Db,
    client: &CloudClient,
    event: &KeptEvent,
    max_reconnections: Option<i64>,
) -> Result<bool, DbError> {
    let sent = client
        .send_event_json(&event.id, &event.data, "", max_reconnections)
        .await;
    match sent {
        Ok(_) => {}
        Err(CloudError::Timeout(error)) => {
            tracing::warn!(
                "The cloud cannot take the kept {} event {}: {error}",
                event.name,
                event.id
            );
            kept::release(db, event.sequence).await?;
            return Ok(false);
        }
        Err(CloudError::Rejected(error)) => {
            tracing::error!(
                "The cloud refused the kept {} event {}: {error}",
                event.name,
                event.id
            );
        }
    }
    kept::delete(db, event.sequence).await?;
    Ok(true)
}
