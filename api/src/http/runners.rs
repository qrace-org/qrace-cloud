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

//! The WebSockets that runners open: those of a device's events, and its link.
//!
//! An event is `{"id": "<uuid>", "name": "<event>", "data": {…}}` in a text message, and is answered with
//! `{"id": "<its id>", "status": "success" | "error", "detail": "<reason>"}`. A runner sends an event again until it is
//! answered, so the same event may come twice.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Path, State, WebSocketUpgrade};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::Response;
use chrono::Utc;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tokio::sync::broadcast::Receiver;

use super::Shared;
use crate::error::ApiError;
use crate::libs::db::DbError;
use crate::services::devices::{
    Calibration, DeviceError, DeviceKey, Handshakes, Properties, make_line,
};
use crate::services::jobs::{JobError, JobUpdate, MAX_UPDATE};

/// How long a runner may say nothing: it sends a ping every 20 seconds.
const MAX_SILENCE: Duration = Duration::from_secs(60);
/// The longest message on a link, where a body comes in pieces.
const MAX_LINK_MESSAGE: usize = 1024 * 1024;
/// The longest event: one of a job, and what is around it.
const MAX_EVENT: usize = MAX_UPDATE + 1024;

/// The header with which a runner and the cloud tell each other their versions.
const VERSION_HEADER: &str = "x-qrace-version";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Something that a runner tells.
#[derive(Debug, Deserialize)]
struct Event {
    id: String,
    name: String,
    /// As it was sent, to be read once: it may be long.
    data: Box<RawValue>,
}

/// What a runner is told of its event.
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
    let revoked = shared.devices.watch_revoked();
    check_runner(&shared, &device, &headers).await?;
    let upgrade = upgrade
        .max_message_size(MAX_EVENT)
        .max_frame_size(MAX_EVENT);
    Ok(upgrade.on_upgrade(async move |socket| {
        let reason = tokio::select! {
            reason = answer_events(&shared, &device, socket) => reason,
            reason = wait_for_revocation(revoked, &device) => reason,
        };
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
    let revoked = shared.devices.watch_revoked();
    let key = check_runner(&shared, &device, &headers).await?;
    let runner = Handshakes::find_runner(&device, &key, &headers);
    let version = read_version(&headers);
    check_version(&device, version.as_deref());
    let devices = &shared.devices;
    devices
        .set_runner_version(&device, version.as_deref())
        .await?;
    let upgrade = upgrade.max_message_size(MAX_LINK_MESSAGE);
    let mut response = upgrade.on_upgrade(async move |socket| {
        tracing::info!("{device} has a link");
        note_online(&shared, &device).await;
        let until = wait_for_revocation(revoked, &device);
        let opened_at = Utc::now();
        let reason = tokio::select! {
            // The link first, as there is nothing to do before it is open.
            biased;
            reason = shared.links.keep(&device, runner, socket, until) => reason,
            never = async {
                shared.forget_soon();
                shared.courier.attend(&device, opened_at).await
            } => match never {},
        };
        tracing::warn!("{device} lost its link: {reason}");
        note_online(&shared, &device).await;
    });
    let version = HeaderValue::from_static(VERSION);
    response.headers_mut().insert(VERSION_HEADER, version);
    Ok(response)
}

/// Refuses a connection that the runner of the device has not signed. Gives the key that it is registered with.
async fn check_runner(
    shared: &Shared,
    device: &str,
    headers: &HeaderMap,
) -> Result<DeviceKey, ApiError> {
    if let Some(key) = shared.devices.find_key(device).await?
        && shared.handshakes.is_from(device, &key, headers)
    {
        return Ok(key);
    }
    tracing::warn!("a connection for {device:?} was refused: its runner did not sign it");
    Err(ApiError::Forbidden(
        "only the runner of the device may do that".to_owned(),
    ))
}

/// Ends once the key of a device counts no more, and says so. If so many keys went at once that some were not told, it ends too:
/// a runner whose key counts still connects again.
async fn wait_for_revocation(mut revoked: Receiver<String>, device: &str) -> String {
    while let Ok(name) = revoked.recv().await {
        if name == device {
            break;
        }
    }
    "its key counts no more".to_owned()
}

/// The version that a runner says that it is of.
fn read_version(headers: &HeaderMap) -> Option<String> {
    let version = headers.get(VERSION_HEADER)?;
    Some(make_line(&String::from_utf8_lossy(version.as_bytes())))
}

/// Logs that the runner of a device is of a version that may not work with this one. An older runner tells none.
fn check_version(device: &str, version: Option<&str>) {
    if let Some(version) = version
        && !is_compatible(version, VERSION)
    {
        tracing::warn!(
            "the runner of {device} is {version} and this cloud is {VERSION}: install versions of the same year and month"
        );
    }
}

/// Whether a runner and a cloud of these versions work together: those of the same year and month do.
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
            Err(_) => return "the runner is silent".to_owned(),
            Ok(None | Some(Ok(Message::Close(_)))) => return "the runner closed it".to_owned(),
            Ok(Some(Err(error))) => return error.to_string(),
            Ok(Some(Ok(Message::Text(text)))) => text,
            Ok(Some(Ok(_))) => continue,
        };
        let reply = match answer_event(shared, device, &text).await {
            Ok(reply) => reply,
            Err(error) => {
                // Without an answer, the runner keeps the event and sends it again.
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

/// Refuses what a runner says of another's device.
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
    fn only_versions_of_the_same_year_and_month_work_together() {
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
