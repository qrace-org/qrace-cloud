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

//! Switching the device off and on, which the cloud is told of at once

use chrono::Utc;

use crate::http::device::Device;
use crate::http::middleware::auth::{check_online, verify_device_admin};
use crate::http::reply::{ApiError, Reply, success};
use crate::http::request::Request;
use crate::http::router::{Route, routes};
use crate::libs::cloud::{DeviceEvent, EventData, SwitchData};
use crate::services::devices::switch;

pub(super) const ROUTES: &[Route] = routes![
    POST "/switch/off" => off(device, request),
    POST "/switch/on" => on(device, request),
];

/// Switches the device off and tells the cloud, for an admin
async fn off(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_device_admin(device, request).await?;
    check_online(device).await?;
    switch::turn_off(&device.db, device.name()).await?;
    let data = EventData::SwitchedOff(SwitchData { date: Utc::now() });
    tell_cloud(device, data, "error sending switch off data: ").await?;
    success(None)
}

/// Switches the device on and tells the cloud, for an admin
async fn on(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_device_admin(device, request).await?;
    switch::turn_on(&device.db, device.name()).await?;
    let data = EventData::SwitchedOn(SwitchData { date: Utc::now() });
    tell_cloud(device, data, "error sending switch on data: ").await?;
    device.wake_heavy_worker();
    success(None)
}

/// Sends the cloud the event now; an error if the cloud does not take it
async fn tell_cloud(device: &Device, data: EventData, error_prefix: &str) -> Result<(), ApiError> {
    let Some(cloud) = device.cloud_client() else {
        return Ok(());
    };
    let event = DeviceEvent::new(data);
    let json = event.to_json()?;
    cloud
        .send_event_json(&event.id, &json, error_prefix, None)
        .await?;
    Ok(())
}
