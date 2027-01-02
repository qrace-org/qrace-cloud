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

//! What a device publishes of itself: its properties and its calibration, which the API
//! serves and the cloud is sent

use crate::libs::cloud::{CloudClient, DeviceEvent, EventData, send_event};
use crate::libs::config::DeviceSettings;
use crate::libs::config::device_parameters::{Device, DeviceCalibration, RunnerConfig};
use crate::libs::config::pyjson::to_model_json;
use crate::libs::db::{Db, DbError};
use crate::services::devices::DevicesError;

/// A device's properties and calibration, as JSON
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceParameters {
    pub device_info: String,
    pub calibration_info: String,
}

/// What the device of the name has published, if it has published
pub async fn get(db: &Db, backend_name: &str) -> Result<Option<DeviceParameters>, DbError> {
    let rows = db
        .fetch(
            "SELECT device_info, calibration_info FROM device_parameters \
             WHERE backend_name = $1",
            &[backend_name.into()],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    Ok(Some(DeviceParameters {
        device_info: row.text(0)?,
        calibration_info: row.text(1)?,
    }))
}

/// Keeps what the device publishes, over what it published before
pub async fn save(
    db: &Db,
    backend_name: &str,
    parameters: &DeviceParameters,
) -> Result<(), DbError> {
    db.execute(
        "INSERT INTO device_parameters (backend_name, device_info, calibration_info) \
         VALUES ($1, $2, $3) ON CONFLICT (backend_name) DO UPDATE SET \
         device_info = excluded.device_info, calibration_info = excluded.calibration_info",
        &[
            backend_name.into(),
            (&parameters.device_info).into(),
            (&parameters.calibration_info).into(),
        ],
    )
    .await?;
    Ok(())
}

/// The calibration the device was last published with
pub async fn calibration(db: &Db, backend_name: &str) -> Result<DeviceCalibration, DevicesError> {
    let parameters = get_published(db, backend_name).await?;
    Ok(serde_json::from_str(&parameters.calibration_info)?)
}

/// Publishes the device, as its heavy worker starts: saves its properties and calibration, and
/// sends them to the cloud
pub async fn publish(
    db: &Db,
    cloud: Option<&CloudClient>,
    settings: &DeviceSettings,
    runner_config: &RunnerConfig,
    calibration: &DeviceCalibration,
) -> Result<(), DevicesError> {
    let info = Device {
        job_days: Some(settings.get_job_days()),
        past_booking_days: settings.past_booking_days,
        ..Device::from_config(runner_config)?
    };
    let parameters = DeviceParameters {
        device_info: to_model_json(&info)?,
        calibration_info: to_model_json(calibration)?,
    };
    save(db, &info.name, &parameters).await?;
    let info = Device {
        // the laboratory's own clients may send pulses all the same
        open_pulse: info.open_pulse && settings.is_cloud_pulse_allowed,
        is_calibration_allowed: settings.is_cloud_calibration_allowed,
        ..info
    };
    for data in [
        EventData::Initialized(Box::new(info)),
        EventData::Recalibrated(Box::new(calibration.clone())),
    ] {
        send_event(db, cloud, &DeviceEvent::new(data)).await?;
    }
    Ok(())
}

/// Publishes the device's new calibration: saves it and sends it to the cloud
pub async fn publish_calibration(
    db: &Db,
    cloud: Option<&CloudClient>,
    backend_name: &str,
    calibration: DeviceCalibration,
) -> Result<(), DevicesError> {
    let mut parameters = get_published(db, backend_name).await?;
    parameters.calibration_info = to_model_json(&calibration)?;
    save(db, backend_name, &parameters).await?;
    let event = DeviceEvent::new(EventData::Recalibrated(Box::new(calibration)));
    send_event(db, cloud, &event).await?;
    Ok(())
}

/// What the device has published, which it must have
async fn get_published(db: &Db, backend_name: &str) -> Result<DeviceParameters, DevicesError> {
    get(db, backend_name)
        .await?
        .ok_or_else(|| DevicesError::NotFound(backend_name.to_owned()))
}
