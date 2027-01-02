// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! What a cloud knows of its devices.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::Row;
use sqlx::any::AnyRow;
use tokio::sync::broadcast;
use utoipa::ToSchema;

use crate::libs::db::Db;
use crate::libs::db::time::{from_millis, to_millis};
use crate::services::devices::error::DeviceError;
use crate::services::devices::keys::DeviceKey;
use crate::services::devices::properties::{Calibration, Properties};

/// How many changes may wait for one who watches.
const MAX_UNSEEN: usize = 256;
/// The fields of [`Device`] that the cloud decides, whatever the runner says of them.
const OWN_FIELDS: [&str; 6] = [
    "registered_at",
    "runner_version",
    "is_online",
    "last_online",
    "is_switched_off",
    "waiting_jobs",
];
/// Each device, with the jobs that have been sent to it and have not started. One whose circuits have not come waits for them,
/// and not for the device.
const SELECT: &str = "SELECT devices.*, (SELECT COUNT(*) FROM jobs WHERE jobs.device = devices.name \
     AND status = 'pending' AND delivery <> 'awaited') AS waiting_jobs FROM devices";

/// A device.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Device {
    #[serde(flatten)]
    pub properties: Properties,
    /// When its runner was registered.
    pub registered_at: DateTime<Utc>,
    /// The version of its runner, as that last said. It is to be of the same year and month as the cloud's.
    pub runner_version: Option<String>,
    /// Whether it takes jobs now.
    pub is_online: bool,
    /// When it last did, if it does not now.
    pub last_online: Option<DateTime<Utc>>,
    /// Whether its operators have switched it off.
    pub is_switched_off: bool,
    /// How many jobs from this cloud wait for it. It may have others, of its own.
    pub waiting_jobs: i64,
}

/// The devices that a cloud has, each with the key of its runner.
#[derive(Debug, Clone)]
pub struct Devices {
    db: Db,
    news: broadcast::Sender<String>,
    revoked: broadcast::Sender<String>,
}

impl Devices {
    /// The devices in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self {
            db,
            news: broadcast::Sender::new(MAX_UNSEEN),
            revoked: broadcast::Sender::new(MAX_UNSEEN),
        }
    }

    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    /// Lists the names of the devices.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_names(&self) -> Result<Vec<String>, DeviceError> {
        let names = sqlx::query_scalar("SELECT name FROM devices ORDER BY name");
        Ok(names.fetch_all(self.db.pool()).await?)
    }

    /// Finds the key of a device's runner. None if there is no such device.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_key(&self, name: &str) -> Result<Option<DeviceKey>, DeviceError> {
        let pem: Option<String> =
            sqlx::query_scalar("SELECT public_key FROM devices WHERE name = $1")
                .bind(name)
                .fetch_optional(self.db.pool())
                .await?;
        match pem {
            Some(pem) => Ok(Some(
                DeviceKey::parse(&pem).map_err(DeviceError::unreadable)?,
            )),
            None => Ok(None),
        }
    }

    /// The names of the devices whose key counts no more, from now on. Watch before you find a key, or miss that it goes.
    #[must_use]
    pub fn watch_revoked(&self) -> broadcast::Receiver<String> {
        self.revoked.subscribe()
    }

    /// The names of the devices that change, from now on.
    #[must_use]
    pub fn watch(&self) -> broadcast::Receiver<String> {
        self.news.subscribe()
    }

    /// Lists the devices, by name. `is_linked` says which has a link now.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list(&self, is_linked: impl Fn(&str) -> bool) -> Result<Vec<Device>, DeviceError> {
        let statement = format!("{SELECT} ORDER BY name");
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .fetch_all(self.db.pool())
            .await?;
        rows.iter()
            .map(|row| read_device(row, &is_linked))
            .collect()
    }

    /// Finds a device.
    ///
    /// # Errors
    ///
    /// Fails if there is none of that name.
    pub async fn get(
        &self,
        name: &str,
        is_linked: impl Fn(&str) -> bool,
    ) -> Result<Device, DeviceError> {
        let statement = format!("{SELECT} WHERE name = $1");
        let row = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(name)
            .fetch_optional(self.db.pool())
            .await?;
        read_device(&row.ok_or(DeviceError::NotFound("device"))?, is_linked)
    }

    /// Finds a device that takes jobs now.
    ///
    /// # Errors
    ///
    /// Fails if there is none of that name, or if it is not online.
    pub async fn get_available(
        &self,
        name: &str,
        is_linked: impl Fn(&str) -> bool,
    ) -> Result<Device, DeviceError> {
        let device = self.get(name, is_linked).await?;
        match device.is_online {
            true => Ok(device),
            false => Err(DeviceError::Unavailable(name.to_owned())),
        }
    }

    /// Finds the last calibration of a device.
    ///
    /// # Errors
    ///
    /// Fails if it has none.
    pub async fn get_calibration(&self, name: &str) -> Result<Calibration, DeviceError> {
        let text: Option<String> = sqlx::query_scalar(
            "SELECT calibration FROM devices WHERE name = $1 AND calibration IS NOT NULL",
        )
        .bind(name)
        .fetch_optional(self.db.pool())
        .await?;
        read_json(&text.ok_or(DeviceError::NotFound("calibration"))?)
    }

    /// Keeps what a device is.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn set_properties(&self, properties: &Properties) -> Result<(), DeviceError> {
        sqlx::query("UPDATE devices SET properties = $1 WHERE name = $2")
            .bind(write_json(properties))
            .bind(&properties.name)
            .execute(self.db.pool())
            .await?;
        self.tell_of(&properties.name);
        Ok(())
    }

    /// Keeps the last calibration of a device.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn set_calibration(&self, calibration: &Calibration) -> Result<(), DeviceError> {
        sqlx::query("UPDATE devices SET calibration = $1 WHERE name = $2")
            .bind(write_json(calibration))
            .bind(&calibration.name)
            .execute(self.db.pool())
            .await?;
        self.tell_of(&calibration.name);
        Ok(())
    }

    /// Keeps whether the operators of a device have switched it off.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn set_switched_off(
        &self,
        name: &str,
        is_switched_off: bool,
    ) -> Result<(), DeviceError> {
        sqlx::query("UPDATE devices SET is_switched_off = $1 WHERE name = $2")
            .bind(i64::from(is_switched_off))
            .bind(name)
            .execute(self.db.pool())
            .await?;
        self.tell_of(name);
        Ok(())
    }

    /// Keeps which version the runner of a device says that it is of, if it does.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn set_runner_version(
        &self,
        name: &str,
        version: Option<&str>,
    ) -> Result<(), DeviceError> {
        sqlx::query("UPDATE devices SET runner_version = $1 WHERE name = $2")
            .bind(version)
            .bind(name)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// Keeps that a device is online now.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn note_online(&self, name: &str) -> Result<(), DeviceError> {
        sqlx::query("UPDATE devices SET last_online_at = $1 WHERE name = $2")
            .bind(to_millis(Utc::now()))
            .bind(name)
            .execute(self.db.pool())
            .await?;
        self.tell_of(name);
        Ok(())
    }

    /// Tells those who watch that a device has changed.
    pub(crate) fn tell_of(&self, name: &str) {
        // It fails if nobody watches.
        let _ = self.news.send(name.to_owned());
    }

    /// Tells the connections of a device's runner that its key counts no more.
    pub(crate) fn revoke(&self, name: &str) {
        // It fails if there are none.
        let _ = self.revoked.send(name.to_owned());
    }
}

/// A device from its row.
fn read_device(row: &AnyRow, is_linked: impl Fn(&str) -> bool) -> Result<Device, DeviceError> {
    let told: Option<String> = row.try_get("properties")?;
    let mut properties = match told {
        Some(text) => read_json(&text)?,
        None => Properties::unknown(row.try_get("name")?),
    };
    for name in OWN_FIELDS {
        properties.others.remove(name);
    }
    let is_switched_off = row.try_get::<i64, _>("is_switched_off")? != 0;
    let is_online = !is_switched_off && is_linked(&properties.name);
    let last_online: Option<i64> = row.try_get("last_online_at")?;
    Ok(Device {
        properties,
        registered_at: from_millis(row.try_get("registered_at")?),
        runner_version: row.try_get("runner_version")?,
        is_online,
        last_online: last_online.filter(|_| !is_online).map(from_millis),
        is_switched_off,
        waiting_jobs: row.try_get("waiting_jobs")?,
    })
}

/// Reads the JSON of a column.
fn read_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, DeviceError> {
    serde_json::from_str(text).map_err(DeviceError::unreadable)
}

/// The JSON for a column.
fn write_json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("what a device tells is plain data")
}
