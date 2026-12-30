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

//! The WebSockets that backends open: those of a device's events, and its link.
//!
//! An event is `{"id": "<uuid>", "name": "<event>", "data": {…}}` in a text message, and is answered with
//! `{"id": "<its id>", "status": "success" | "error", "detail": "<reason>"}`. A backend sends an event again until it is
//! answered, so the same event may come twice.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Path, State, WebSocketUpgrade};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::Response;
use qrace_cloud_db::DbError;
use qrace_cloud_devices::{Calibration, DeviceError, Properties, make_line};
use qrace_cloud_jobs::{JobError, JobUpdate, MAX_UPDATE};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::Shared;
use crate::error::ApiError;

/// How long a backend may say nothing: it sends a ping every 20 seconds.
const MAX_SILENCE: Duration = Duration::from_secs(60);
/// The longest message on a link, where a body comes in pieces.
const MAX_LINK_MESSAGE: usize = 1024 * 1024;
/// The longest event: one of a job, and what is around it.
const MAX_EVENT: usize = MAX_UPDATE + 1024;

/// The header with which a runner and the cloud tell each other their versions.
const VERSION_HEADER: &str = "x-qrace-version";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Something that a backend tells.
#[derive(Debug, Deserialize)]
struct Event {
    id: String,
    name: String,
    /// As it was sent, to be read once: it may be long.
    data: Box<RawValue>,
}

/// What a backend is told of its event.
#[derive(Debug, Serialize)]
struct Reply {
    id: String,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

/// Takes the events of a device.
pub async fn take_events(
    State(shared): State<Arc<Shared>>,
    Path(device): Path<String>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    check_backend(&shared, &device, &headers)?;
    let upgrade = upgrade
        .max_message_size(MAX_EVENT)
        .max_frame_size(MAX_EVENT);
    Ok(upgrade.on_upgrade(async move |socket| {
        let reason = answer_events(&shared, &device, socket).await;
        tracing::debug!("a connection for the events of {device} ended: {reason}");
    }))
}

/// Keeps the link of a device.
pub async fn keep_link(
    State(shared): State<Arc<Shared>>,
    Path(device): Path<String>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    check_backend(&shared, &device, &headers)?;
    check_version(&device, &headers);
    let upgrade = upgrade.max_message_size(MAX_LINK_MESSAGE);
    let mut response = upgrade.on_upgrade(async move |socket| {
        tracing::info!("{device} has a link");
        note_online(&shared, &device).await;
        let reason = tokio::select! {
            // The link first, as there is nothing to do before it is open.
            biased;
            reason = shared.links.keep(&device, socket) => reason,
            never = shared.courier.attend(&device) => match never {},
        };
        tracing::warn!("{device} lost its link: {reason}");
        note_online(&shared, &device).await;
    });
    let version = HeaderValue::from_static(VERSION);
    response.headers_mut().insert(VERSION_HEADER, version);
    Ok(response)
}

/// Refuses a connection that the backend of the device has not signed.
fn check_backend(shared: &Shared, device: &str, headers: &HeaderMap) -> Result<(), ApiError> {
    if shared.handshakes.is_from(device, headers) {
        return Ok(());
    }
    tracing::warn!("a connection for {device:?} was refused: its backend did not sign it");
    Err(ApiError::Forbidden(
        "only the backend of the device may do that".to_owned(),
    ))
}

/// Logs that the runner of a device is of a version that may not work with this one. An older runner tells none.
fn check_version(device: &str, headers: &HeaderMap) {
    let Some(version) = headers.get(VERSION_HEADER) else {
        return;
    };
    let version = make_line(&String::from_utf8_lossy(version.as_bytes()));
    if !is_compatible(&version, VERSION) {
        tracing::warn!(
            "the runner of {device} is {version} and this cloud is {VERSION}: install the same minor version of both"
        );
    }
}

/// Whether a runner and a cloud of these versions work together: those of the same year and minor version do.
fn is_compatible(runner: &str, cloud: &str) -> bool {
    runner.split('.').take(2).eq(cloud.split('.').take(2))
}

/// Keeps when a device was online last. A fault is logged, as the link does not depend on it.
async fn note_online(shared: &Shared, device: &str) {
    if let Err(error) = shared.devices.note_online(device).await {
        tracing::error!("when {device} was online is not kept: {error}");
    }
}

/// Answers the events of a WebSocket until it ends, and gives why it did.
async fn answer_events(shared: &Shared, device: &str, mut socket: WebSocket) -> String {
    loop {
        let text = match tokio::time::timeout(MAX_SILENCE, socket.recv()).await {
            Err(_) => return "the backend is silent".to_owned(),
            Ok(None | Some(Ok(Message::Close(_)))) => return "the backend closed it".to_owned(),
            Ok(Some(Err(error))) => return error.to_string(),
            Ok(Some(Ok(Message::Text(text)))) => text,
            Ok(Some(Ok(_))) => continue,
        };
        let reply = match answer_event(shared, device, &text).await {
            Ok(reply) => reply,
            Err(error) => {
                // Without an answer, the backend keeps the event and sends it again.
                tracing::error!("an event of {device} is not kept: {error}");
                return "the cloud has a fault".to_owned();
            }
        };
        let reply = serde_json::to_string(&reply).expect("a reply is plain data");
        if let Err(error) = socket.send(Message::Text(reply.into())).await {
            return error.to_string();
        }
    }
}

/// Does what an event says. An event that makes no sense is refused, and does not come again.
async fn answer_event(shared: &Shared, device: &str, text: &str) -> Result<Reply, DbError> {
    let event: Event = match serde_json::from_str(text) {
        Ok(event) => event,
        Err(error) => return Ok(Reply::refuse("unknown".to_owned(), error.to_string())),
    };
    match handle_event(shared, device, &event).await {
        Ok(()) => Ok(Reply {
            id: event.id,
            status: "success",
            detail: None,
        }),
        Err(JobError::Database(error)) if !error.is_of_value() => Err(error),
        Err(error) => {
            tracing::warn!(
                "{device}'s event {} is refused: {error}",
                make_line(&event.name)
            );
            Ok(Reply::refuse(event.id, error.to_string()))
        }
    }
}

/// Keeps what an event says.
async fn handle_event(shared: &Shared, device: &str, event: &Event) -> Result<(), JobError> {
    let devices = &shared.devices;
    match event.name.as_str() {
        "initialized" => {
            let properties: Properties = read_data(&event.data)?;
            check_name(device, &properties.name)?;
            Ok(devices.set_properties(&properties).await?)
        }
        "recalibrated" => {
            let calibration: Calibration = read_data(&event.data)?;
            check_name(device, &calibration.name)?;
            Ok(devices.set_calibration(&calibration).await?)
        }
        "job_updated" => {
            let update: JobUpdate = read_data(&event.data)?;
            shared.jobs.apply(device, &update).await
        }
        "switched_off" => Ok(devices.set_switched_off(device, true).await?),
        "switched_on" => Ok(devices.set_switched_off(device, false).await?),
        _ => Err(JobError::NotFound("event")),
    }
}

/// Reads the data of an event.
fn read_data<T: DeserializeOwned>(data: &RawValue) -> Result<T, DeviceError> {
    serde_json::from_str(data.get()).map_err(DeviceError::unreadable)
}

/// Refuses what a backend says of another's device.
fn check_name(device: &str, name: &str) -> Result<(), DeviceError> {
    if device == name {
        return Ok(());
    }
    Err(DeviceError::unreadable(format!(
        "it is of {name:?}, not of {device:?}"
    )))
}

impl Reply {
    /// The reply to an event that is not kept, with the reason.
    fn refuse(id: String, detail: String) -> Self {
        Self {
            id,
            status: "error",
            detail: Some(detail),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_versions_of_the_same_year_and_minor_version_work_together() {
        for (runner, is_expected) in [
            ("2027.1.0", true),
            ("2027.1.3-rc.1", true),
            ("2027.2.0", false),
            ("2027.10.0", false),
            ("2028.1.0", false),
            ("", false),
        ] {
            assert_eq!(is_compatible(runner, "2027.1.0"), is_expected, "{runner}");
        }
    }
}
