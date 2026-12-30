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

use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use qrace_cloud_db::Db;
use qrace_cloud_db::time::{from_millis, to_millis};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use sqlx::any::AnyRow;
use tokio::sync::broadcast;
use utoipa::ToSchema;

use crate::error::DeviceError;
use crate::keys::DeviceKey;
use crate::properties::{Calibration, Properties};

/// A device that a cloud takes, as its file `cloud.toml` says.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceConfig {
    /// The name that its backend has for it.
    pub name: String,
    /// The file of its public key.
    pub public_key: PathBuf,
}

/// How many changes may wait for one who watches.
const MAX_UNSEEN: usize = 256;
/// The fields of [`Device`] that the cloud decides, whatever the backend says of them.
const OWN_FIELDS: [&str; 4] = [
    "is_online",
    "last_online",
    "is_switched_off",
    "waiting_jobs",
];
/// Each device, with the jobs that have been sent to it and have not started. One whose circuits have not come waits for them,
/// and not for the device.
const SELECT: &str = "SELECT devices.*, (SELECT COUNT(*) FROM jobs WHERE jobs.device = devices.name \
     AND status = 'pending' AND delivery <> 'awaited') AS waiting_jobs FROM devices WHERE properties IS NOT NULL";

/// A device.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Device {
    #[serde(flatten)]
    pub properties: Properties,
    /// Whether it takes jobs now.
    pub is_online: bool,
    /// When it last did, if it does not now.
    pub last_online: Option<DateTime<Utc>>,
    /// Whether its operators have switched it off.
    pub is_switched_off: bool,
    /// How many jobs from this cloud wait for it. It may have others, of its own.
    pub waiting_jobs: i64,
}

/// The devices that a cloud is configured with, and what its database knows of them.
#[derive(Debug, Clone)]
pub struct Devices {
    db: Db,
    names: Vec<String>,
    news: broadcast::Sender<String>,
}

impl Devices {
    /// The devices in a database, of which those that are configured are there.
    #[must_use]
    pub fn new(db: Db, configs: &[DeviceConfig]) -> Self {
        let mut names: Vec<String> = configs.iter().map(|config| config.name.clone()).collect();
        names.sort();
        Self {
            db,
            names,
            news: broadcast::Sender::new(MAX_UNSEEN),
        }
    }

    /// The names of the devices that are configured.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The names of the devices that change, from now on.
    #[must_use]
    pub fn watch(&self) -> broadcast::Receiver<String> {
        self.news.subscribe()
    }

    /// Reads the keys of the devices, by name.
    ///
    /// # Errors
    ///
    /// Fails if two devices have one name, if a name does not fit into an address, or if a key cannot be read.
    pub fn read_keys(configs: &[DeviceConfig]) -> Result<HashMap<String, DeviceKey>, String> {
        let mut keys = HashMap::new();
        for DeviceConfig { name, public_key } in configs {
            let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "-_.".contains(letter);
            if name.is_empty() || !name.chars().all(is_plain) {
                return Err(format!(
                    "{name:?} is no name: it has letters from a to z, digits and -_. only"
                ));
            }
            let key = DeviceKey::read(public_key).map_err(|error| error.to_string())?;
            if keys.insert(name.clone(), key).is_some() {
                return Err(format!("{name} is there twice"));
            }
        }
        Ok(keys)
    }

    /// Lists the devices that have told what they are, by name. `is_linked` says which has a link now.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list(&self, is_linked: impl Fn(&str) -> bool) -> Result<Vec<Device>, DeviceError> {
        let statement = format!("{SELECT} ORDER BY name");
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .fetch_all(self.db.pool())
            .await?;
        let mut devices = Vec::new();
        for row in &rows {
            let device = read_device(row, &is_linked)?;
            if self.names.contains(&device.properties.name) {
                devices.push(device);
            }
        }
        Ok(devices)
    }

    /// Finds a device that has told what it is.
    ///
    /// # Errors
    ///
    /// Fails if there is none of that name.
    pub async fn get(
        &self,
        name: &str,
        is_linked: impl Fn(&str) -> bool,
    ) -> Result<Device, DeviceError> {
        let statement = format!("{SELECT} AND name = $1");
        let row = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(name)
            .fetch_optional(self.db.pool())
            .await?;
        match row {
            Some(row) if self.names.iter().any(|known| known == name) => {
                read_device(&row, is_linked)
            }
            _ => Err(DeviceError::NotFound("device")),
        }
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
        let is_known = self.names.iter().any(|known| known == name);
        let text = text
            .filter(|_| is_known)
            .ok_or(DeviceError::NotFound("calibration"))?;
        read_json(&text)
    }

    /// Keeps what a device is.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn set_properties(&self, properties: &Properties) -> Result<(), DeviceError> {
        sqlx::query(
            "INSERT INTO devices (name, is_switched_off, properties) VALUES ($1, 0, $2) \
             ON CONFLICT (name) DO UPDATE SET properties = excluded.properties",
        )
        .bind(&properties.name)
        .bind(write_json(properties))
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
        sqlx::query(
            "INSERT INTO devices (name, is_switched_off, calibration) VALUES ($1, 0, $2) \
             ON CONFLICT (name) DO UPDATE SET calibration = excluded.calibration",
        )
        .bind(&calibration.name)
        .bind(write_json(calibration))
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
        sqlx::query(
            "INSERT INTO devices (name, is_switched_off) VALUES ($1, $2) \
             ON CONFLICT (name) DO UPDATE SET is_switched_off = excluded.is_switched_off",
        )
        .bind(name)
        .bind(i64::from(is_switched_off))
        .execute(self.db.pool())
        .await?;
        self.tell_of(name);
        Ok(())
    }

    /// Keeps that a device is online now.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn note_online(&self, name: &str) -> Result<(), DeviceError> {
        sqlx::query(
            "INSERT INTO devices (name, is_switched_off, last_online_at) VALUES ($1, 0, $2) \
             ON CONFLICT (name) DO UPDATE SET last_online_at = excluded.last_online_at",
        )
        .bind(name)
        .bind(to_millis(Utc::now()))
        .execute(self.db.pool())
        .await?;
        self.tell_of(name);
        Ok(())
    }

    /// Tells those who watch that a device has changed.
    fn tell_of(&self, name: &str) {
        // It fails if nobody watches.
        let _ = self.news.send(name.to_owned());
    }
}

/// A device from its row.
fn read_device(row: &AnyRow, is_linked: impl Fn(&str) -> bool) -> Result<Device, DeviceError> {
    let mut properties: Properties = read_json(row.try_get("properties")?)?;
    for name in OWN_FIELDS {
        properties.others.remove(name);
    }
    let is_switched_off = row.try_get::<i64, _>("is_switched_off")? != 0;
    let is_online = !is_switched_off && is_linked(&properties.name);
    let last_online: Option<i64> = row.try_get("last_online_at")?;
    Ok(Device {
        properties,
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
