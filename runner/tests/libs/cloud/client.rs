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

//! The client that sends the device's events to the cloud

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use qrace_runner::libs::cloud::{CloudClient, CloudError, DeviceEvent, EventData, SwitchData};
use qrace_runner::libs::config::{Devices, SettingsContext};
use serde_json::Value;
use tokio::net::TcpListener;

use crate::utils::cloud;
use crate::utils::cloud::MockCloud;

/// An event of the device being switched on
fn switched_on() -> DeviceEvent {
    DeviceEvent::new(EventData::SwitchedOn(SwitchData {
        date: chrono::Utc::now(),
    }))
}

/// Sends the event, and gets the cloud's reply
async fn send(client: &CloudClient, event: &DeviceEvent) -> Result<Value, CloudError> {
    client
        .send_event_json(&event.id, &event.to_json().unwrap(), "", None)
        .await
}

#[tokio::test]
async fn an_event_is_sent_and_answered() {
    let cloud = MockCloud::start().await;
    let event = switched_on();

    let response = send(&cloud.client("private-runner-key.pem"), &event)
        .await
        .unwrap();

    assert_eq!(response["status"], "success");
    assert_eq!(cloud.sent_ids(), [event.id]);
}

#[tokio::test]
async fn an_event_cloud_rejects_is_an_error() {
    let cloud = MockCloud::start().await;
    cloud.state.lock().unwrap().rejected_event_names = vec!["switched_on".to_owned()];

    let error = send(&cloud.client("private-runner-key.pem"), &switched_on())
        .await
        .unwrap_err();

    assert!(matches!(error, CloudError::Rejected(detail) if detail.contains("rejected")));
}

#[tokio::test]
async fn an_event_cloud_does_not_answer_times_out() {
    let cloud = MockCloud::start().await;
    cloud.state.lock().unwrap().is_silent = true;

    let error = send(&cloud.client("private-runner-key.pem"), &switched_on())
        .await
        .unwrap_err();

    assert!(matches!(error, CloudError::Timeout(text) if text.starts_with("timed out in ")));
}

#[tokio::test]
async fn an_event_whose_connection_dropped_before_its_reply_is_resent() {
    let cloud = MockCloud::start().await;
    cloud.state.lock().unwrap().should_drop_next = true;
    let event = switched_on();

    let response = send(&cloud.client("private-runner-key.pem"), &event)
        .await
        .unwrap();

    assert_eq!(response["status"], "success");
    let state = cloud.state.lock().unwrap();
    let sent: Vec<usize> = state.connections.iter().map(|c| c.events.len()).collect();
    assert_eq!(sent, [1, 1]);
}

#[tokio::test]
async fn an_open_connection_is_kept() {
    let cloud = MockCloud::start().await;
    let client = cloud.client("private-runner-key.pem");

    let connected = [
        client.ensure_connected().await,
        client.ensure_connected().await,
    ];

    assert_eq!(connected, [true, true]);
    assert_eq!(cloud.state.lock().unwrap().connections.len(), 1);
}

#[tokio::test]
async fn a_connection_cloud_dropped_is_reopened_once_cloud_is_back() {
    let cloud = MockCloud::start().await;
    let client = cloud.client("private-runner-key.pem");

    client.ensure_connected().await;
    cloud.set_unreachable(true).await;
    let is_connected_while_down = client.ensure_connected().await;
    cloud.set_unreachable(false).await;
    let is_connected = client.ensure_connected().await;

    assert_eq!((is_connected_while_down, is_connected), (false, true));
    let state = cloud.state.lock().unwrap();
    let open: Vec<bool> = state.connections.iter().map(|c| c.is_open).collect();
    assert_eq!(open, [false, true]);
}

#[tokio::test]
async fn a_connection_signed_with_another_key_is_refused() {
    let cloud = MockCloud::start().await;

    let error = send(&cloud.client("cloud_private_key.pem"), &switched_on())
        .await
        .unwrap_err();

    assert!(
        matches!(&error, CloudError::Timeout(text) if text == "maximum connection attempts 3 exceeded"),
        "{error}"
    );
    assert!(cloud.state.lock().unwrap().connections.is_empty());
}

#[tokio::test]
async fn messages_that_are_not_the_reply_are_skipped() {
    let cloud = MockCloud::start().await;
    cloud.state.lock().unwrap().should_chatter = true;

    let response = send(&cloud.client("private-runner-key.pem"), &switched_on())
        .await
        .unwrap();

    assert_eq!(response["status"], "success");
}

/// The client of a device whose cloud is at this address, waiting as these variables say
fn client_of_settings(address: &str, extra: &[(&str, &str)]) -> (tempfile::TempDir, CloudClient) {
    let folder = tempfile::tempdir().unwrap();
    let key = |name: &str| cloud::fixture(name).display().to_string();
    let mut values = vec![
        ("DEFAULT_PREFIX", "loke".to_owned()),
        ("JWT_SECRET", "secret".to_owned()),
        ("CLOUD_PUBLIC_KEY_PATH", key("cloud_public_key.pem")),
        ("PRIVATE_KEY_FILE", key("private-runner-key.pem")),
        ("CLOUD_URL", format!("http://{address}")),
        ("CLOUD_RESPONSE_TIMEOUT", "3600".to_owned()),
        ("CLOUD_CONNECTION_TIMEOUT", "0.05".to_owned()),
    ];
    values.extend(
        extra
            .iter()
            .map(|(name, value)| (*name, (*value).to_owned())),
    );
    let text: String = values
        .iter()
        .map(|(name, value)| format!("QRACE_RUNNER_{name}={value}\n"))
        .collect();
    let env_file = folder.path().join("device.env");
    std::fs::write(&env_file, text).unwrap();
    let context = SettingsContext {
        environment: Default::default(),
        current_dir: folder.path().to_owned(),
        app_root: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")),
    };
    let devices = Devices::load(&[env_file], &context).unwrap();
    let client = CloudClient::from_settings(
        devices.default_device(),
        cloud::private_key("private-runner-key.pem"),
    );
    (folder, client.expect("a cloud"))
}

/// A server that counts its connections and closes each before the handshake
async fn refusing_server() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let count = Arc::new(AtomicUsize::new(0));
    let counted = count.clone();
    tokio::spawn(async move {
        while listener.accept().await.is_ok() {
            counted.fetch_add(1, Ordering::SeqCst);
        }
    });
    (address, count)
}

#[tokio::test]
async fn cloud_client_reconnects_as_often_as_the_settings_say() {
    let (address, connections) = refusing_server().await;
    let (_folder, client) = client_of_settings(
        &address,
        &[
            ("CLOUD_CONNECTION_MAX_ATTEMPTS", "2"),
            ("CLOUD_MAX_RECONNECTION_DELAY", "0.01"),
        ],
    );

    let error = send(&client, &switched_on()).await.unwrap_err();

    assert!(
        matches!(&error, CloudError::Timeout(text) if text == "maximum connection attempts 3 exceeded"),
        "{error}"
    );
    assert_eq!(connections.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn cloud_client_waits_no_longer_than_the_settings_say() {
    let (address, connections) = refusing_server().await;
    let (_folder, client) = client_of_settings(
        &address,
        &[
            ("CLOUD_CONNECTION_MAX_ATTEMPTS", "3"),
            ("CLOUD_MAX_RECONNECTION_DELAY", "0.5"),
        ],
    );
    let started = std::time::Instant::now();

    send(&client, &switched_on()).await.unwrap_err();

    // three delays of half a second, none after the last attempt
    let waited = started.elapsed().as_secs_f64();
    assert!((1.5..3.0).contains(&waited), "{waited}");
    assert_eq!(connections.load(Ordering::SeqCst), 4);
}
