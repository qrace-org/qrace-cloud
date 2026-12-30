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

//! The device's properties

use crate::http::device::Device;
use crate::http::middleware::auth::{list_devices_of_client, verify_caller};
use crate::http::reply::{ApiError, Reply, not_found, plain};
use crate::http::request::Request;
use crate::http::router::{Route, routes};
use crate::http::server::Api;
use crate::libs::config::device_parameters::{Device as DeviceInfo, DeviceCalibration};
use crate::services::devices::{DeviceParameters, parameters};

pub(super) const ROUTES: &[Route] = routes![
    GET "/devices" => list_devices(api, request),
    GET "/static-properties" => static_properties(device, request),
    GET "/dynamic-properties" => dynamic_properties(device, request),
];

/// The names of the devices that the registered client may use
async fn list_devices(api: &Api, request: &Request) -> Result<Reply, ApiError> {
    let devices = list_devices_of_client(api.devices(), request).await?;
    let names: Vec<&str> = devices.iter().map(|device| device.name()).collect();
    plain(&names)
}

/// The device's properties, as its heavy worker published them
async fn static_properties(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_caller(device, request).await?;
    let info: DeviceInfo = serde_json::from_str(&get_published(device).await?.device_info)?;
    plain(&info)
}

/// The device's latest calibration, for any user of the cloud's or of a client's
async fn dynamic_properties(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_caller(device, request).await?;
    plain(&get_calibration(device).await?)
}

/// What the heavy worker last published of the device
async fn get_published(device: &Device) -> Result<DeviceParameters, ApiError> {
    let name = &device.runner_config.name;
    let parameters = parameters::get(&device.db, name).await?;
    parameters.ok_or_else(|| not_found(format!("'{name}' not found")))
}

/// The calibration the device has now
pub(super) async fn get_calibration(device: &Device) -> Result<DeviceCalibration, ApiError> {
    Ok(parameters::calibration(&device.db, &device.runner_config.name).await?)
}
