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

//! The client that sends the device's events to MSS

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::mss::MockMss;
use qrace_backend_config::{Devices, SettingsContext};
use qrace_backend_mss::{DeviceEvent, EventData, MssClient, MssError, SwitchData};
use serde_json::Value;
use tokio::net::TcpListener;

/// An event of the device being switched on
fn switched_on() -> DeviceEvent {
    DeviceEvent::new(EventData::SwitchedOn(SwitchData {
        date: chrono::Utc::now(),
    }))
}

/// Sends the event, and gets MSS's reply
async fn send(client: &MssClient, event: &DeviceEvent) -> Result<Value, MssError> {
    client
        .send_event_json(&event.id, &event.to_json().unwrap(), "", None)
        .await
}

#[tokio::test]
async fn an_event_is_sent_and_answered() {
    let mss = MockMss::start().await;
    let event = switched_on();

    let response = send(&mss.client("private-backend-key.pem"), &event)
        .await
        .unwrap();

    assert_eq!(response["status"], "success");
    assert_eq!(mss.sent_ids(), [event.id]);
}

#[tokio::test]
async fn an_event_mss_rejects_is_an_error() {
    let mss = MockMss::start().await;
    mss.state.lock().unwrap().rejected_event_names = vec!["switched_on".to_owned()];

    let error = send(&mss.client("private-backend-key.pem"), &switched_on())
        .await
        .unwrap_err();

    assert!(matches!(error, MssError::Rejected(detail) if detail.contains("rejected")));
}

#[tokio::test]
async fn an_event_mss_does_not_answer_times_out() {
    let mss = MockMss::start().await;
    mss.state.lock().unwrap().is_silent = true;

    let error = send(&mss.client("private-backend-key.pem"), &switched_on())
        .await
        .unwrap_err();

    assert!(matches!(error, MssError::Timeout(text) if text.starts_with("timed out in ")));
}

#[tokio::test]
async fn an_event_whose_connection_dropped_before_its_reply_is_resent() {
    let mss = MockMss::start().await;
    mss.state.lock().unwrap().should_drop_next = true;
    let event = switched_on();

    let response = send(&mss.client("private-backend-key.pem"), &event)
        .await
        .unwrap();

    assert_eq!(response["status"], "success");
    let state = mss.state.lock().unwrap();
    let sent: Vec<usize> = state.connections.iter().map(|c| c.events.len()).collect();
    assert_eq!(sent, [1, 1]);
}

#[tokio::test]
async fn an_open_connection_is_kept() {
    let mss = MockMss::start().await;
    let client = mss.client("private-backend-key.pem");

    let connected = [
        client.ensure_connected().await,
        client.ensure_connected().await,
    ];

    assert_eq!(connected, [true, true]);
    assert_eq!(mss.state.lock().unwrap().connections.len(), 1);
}

#[tokio::test]
async fn a_connection_mss_dropped_is_reopened_once_mss_is_back() {
    let mss = MockMss::start().await;
    let client = mss.client("private-backend-key.pem");

    client.ensure_connected().await;
    mss.set_unreachable(true).await;
    let is_connected_while_down = client.ensure_connected().await;
    mss.set_unreachable(false).await;
    let is_connected = client.ensure_connected().await;

    assert_eq!((is_connected_while_down, is_connected), (false, true));
    let state = mss.state.lock().unwrap();
    let open: Vec<bool> = state.connections.iter().map(|c| c.is_open).collect();
    assert_eq!(open, [false, true]);
}

#[tokio::test]
async fn a_connection_signed_with_another_key_is_refused() {
    let mss = MockMss::start().await;

    let error = send(&mss.client("mss_private_key.pem"), &switched_on())
        .await
        .unwrap_err();

    assert!(
        matches!(&error, MssError::Timeout(text) if text == "maximum connection attempts 3 exceeded"),
        "{error}"
    );
    assert!(mss.state.lock().unwrap().connections.is_empty());
}

#[tokio::test]
async fn messages_that_are_not_the_reply_are_skipped() {
    let mss = MockMss::start().await;
    mss.state.lock().unwrap().should_chatter = true;

    let response = send(&mss.client("private-backend-key.pem"), &switched_on())
        .await
        .unwrap();

    assert_eq!(response["status"], "success");
}

/// The client of a device whose MSS is at this address, waiting as these variables say
fn client_of_settings(address: &str, extra: &[(&str, &str)]) -> (tempfile::TempDir, MssClient) {
    let folder = tempfile::tempdir().unwrap();
    let key = |name: &str| common::mss::fixture(name).display().to_string();
    let mut values = vec![
        ("DEFAULT_PREFIX", "loke".to_owned()),
        ("JWT_SECRET", "secret".to_owned()),
        ("MSS_PUBLIC_KEY_PATH", key("mss_public_key.pem")),
        ("PRIVATE_KEY_FILE", key("private-backend-key.pem")),
        ("MSS_MACHINE_ROOT_URL", format!("http://{address}")),
        ("MSS_RESPONSE_TIMEOUT", "3600".to_owned()),
        ("MSS_CONNECTION_TIMEOUT", "0.05".to_owned()),
    ];
    values.extend(
        extra
            .iter()
            .map(|(name, value)| (*name, (*value).to_owned())),
    );
    let text: String = values
        .iter()
        .map(|(name, value)| format!("QRACE_BACKEND_{name}={value}\n"))
        .collect();
    let env_file = folder.path().join("device.env");
    std::fs::write(&env_file, text).unwrap();
    let context = SettingsContext {
        environment: Default::default(),
        current_dir: folder.path().to_owned(),
        app_root: std::path::PathBuf::from(env!("REPOSITORY_ROOT")),
    };
    let devices = Devices::load(&[env_file], &context).unwrap();
    let client = MssClient::from_settings(
        devices.default_device(),
        common::mss::private_key("private-backend-key.pem"),
    );
    (folder, client)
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
async fn mss_client_reconnects_as_often_as_the_settings_say() {
    let (address, connections) = refusing_server().await;
    let (_folder, client) = client_of_settings(
        &address,
        &[
            ("MSS_CONNECTION_MAX_ATTEMPTS", "2"),
            ("MSS_MAX_RECONNECTION_DELAY", "0.01"),
        ],
    );

    let error = send(&client, &switched_on()).await.unwrap_err();

    assert!(
        matches!(&error, MssError::Timeout(text) if text == "maximum connection attempts 3 exceeded"),
        "{error}"
    );
    assert_eq!(connections.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn mss_client_waits_no_longer_than_the_settings_say() {
    let (address, connections) = refusing_server().await;
    let (_folder, client) = client_of_settings(
        &address,
        &[
            ("MSS_CONNECTION_MAX_ATTEMPTS", "3"),
            ("MSS_MAX_RECONNECTION_DELAY", "0.5"),
        ],
    );
    let started = std::time::Instant::now();

    send(&client, &switched_on()).await.unwrap_err();

    // three delays of half a second, none after the last attempt
    let waited = started.elapsed().as_secs_f64();
    assert!((1.5..3.0).contains(&waited), "{waited}");
    assert_eq!(connections.load(Ordering::SeqCst), 4);
}
