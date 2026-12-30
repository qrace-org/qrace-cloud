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

//! Switching the device off and on, which MSS is told of at once

use chrono::Utc;
use qrace_backend_devices::switch;
use qrace_backend_mss::{DeviceEvent, EventData, SwitchData};
use serde::Serialize;

use crate::http::device::Device;
use crate::http::middleware::auth::{check_online, verify_mss_admin, verify_mss_user};
use crate::http::reply::{ApiError, Reply, plain, success};
use crate::http::request::Request;
use crate::http::router::{Route, routes};

pub(super) const ROUTES: &[Route] = routes![
    POST "/switch/off" => off(device, request),
    POST "/switch/on" => on(device, request),
    GET "/switch/status" => status(device, request),
];

/// Switches the device off and tells MSS, for an admin
async fn off(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_mss_admin(device, request).await?;
    check_online(device).await?;
    switch::turn_off(&device.db, device.name()).await?;
    let data = EventData::SwitchedOff(SwitchData { date: Utc::now() });
    tell_mss(device, data, "error sending switch off data: ").await?;
    success(None)
}

/// Switches the device on and tells MSS, for an admin
async fn on(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_mss_admin(device, request).await?;
    switch::turn_on(&device.db, device.name()).await?;
    let data = EventData::SwitchedOn(SwitchData { date: Utc::now() });
    tell_mss(device, data, "error sending switch on data: ").await?;
    device.wake_heavy_worker();
    success(None)
}

/// Whether the device is on
#[derive(Serialize)]
struct Status {
    status: &'static str,
}

/// Whether the device is on
async fn status(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_mss_user(device, request).await?;
    let is_off = switch::is_off(&device.db, device.name()).await?;
    plain(&Status {
        status: if is_off { "OFF" } else { "ON" },
    })
}

/// Sends MSS the event now; an error if MSS does not take it
async fn tell_mss(device: &Device, data: EventData, error_prefix: &str) -> Result<(), ApiError> {
    let event = DeviceEvent::new(data);
    let json = event.to_json()?;
    device
        .mss
        .send_event_json(&event.id, &json, error_prefix, None)
        .await?;
    Ok(())
}
