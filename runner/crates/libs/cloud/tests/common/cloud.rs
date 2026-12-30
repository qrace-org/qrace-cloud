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

//! The cloud end of the websockets the runner opens: it records the events sent on each, and can
//! refuse an event, stay silent, drop a connection before its reply, or refuse to connect,
//! as the cloud may

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use futures_util::{SinkExt, StreamExt};
use qrace_runner_cloud::{CloudClient, CloudClientOptions, PrivateKey, Proxies, PublicKey};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};

/// A file of the repository's test fixtures
pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("REPOSITORY_ROOT"))
        .join("tests/fixtures")
        .join(name)
}

/// The private key of the fixture of this name
pub fn private_key(name: &str) -> PrivateKey {
    PrivateKey::load(&fixture(name), None).expect("a test key")
}

/// What one connection to the mock cloud saw
#[derive(Debug, Default)]
pub struct Connection {
    pub events: Vec<Value>,
    pub frames: Vec<String>,
    pub path: String,
    pub device: String,
    pub is_open: bool,
}

/// The connections made so far, and how the mock is to misbehave
#[derive(Debug, Default)]
pub struct State {
    pub connections: Vec<Connection>,
    pub rejected_event_names: Vec<String>,
    pub is_silent: bool,
    pub should_drop_next: bool,
    /// whether each reply is preceded by messages that are not it
    pub should_chatter: bool,
    pub is_unreachable: bool,
    pub refused_handshakes: usize,
}

/// A websocket server on the loopback that takes events as the cloud does
pub struct MockCloud {
    pub state: Arc<Mutex<State>>,
    pub url: String,
    unreachable: watch::Sender<bool>,
}

impl MockCloud {
    /// A mock cloud that accepts connections until the test ends
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let url = format!("ws://{}", listener.local_addr().expect("an address"));
        let state = Arc::new(Mutex::new(State::default()));
        let (unreachable, _) = watch::channel(false);
        let shared = state.clone();
        let watched = unreachable.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                if *watched.borrow() {
                    continue;
                }
                tokio::spawn(serve(stream, shared.clone(), watched.subscribe()));
            }
        });
        Self {
            state,
            url,
            unreachable,
        }
    }

    /// Refuses connections, having dropped those it had, or takes them again
    pub async fn set_unreachable(&self, is_unreachable: bool) {
        self.state.lock().unwrap().is_unreachable = is_unreachable;
        self.unreachable.send_replace(is_unreachable);
        // until the connections have been dropped
        for _ in 0..200 {
            let has_open = self
                .state
                .lock()
                .unwrap()
                .connections
                .iter()
                .any(|c| c.is_open);
            if !is_unreachable || !has_open {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }

    /// The ids of the events sent on every connection, in order
    pub fn sent_ids(&self) -> Vec<String> {
        let state = self.state.lock().unwrap();
        state
            .connections
            .iter()
            .flat_map(|connection| &connection.events)
            .map(|event| event["id"].as_str().unwrap_or_default().to_owned())
            .collect()
    }

    /// The events of every connection, in order
    pub fn sent_events(&self) -> Vec<Value> {
        let state = self.state.lock().unwrap();
        state
            .connections
            .iter()
            .flat_map(|connection| connection.events.clone())
            .collect()
    }

    /// A client of this cloud, as the Python tests' is
    pub fn client(&self, key: &str) -> CloudClient {
        CloudClient::new(
            format!("{}/devices/ws/loke", self.url),
            "loke",
            private_key(key),
            CloudClientOptions {
                response_timeout: 1.0,
                max_reconnections: Some(2),
                max_reconnection_delay: 0.0,
                // whatever proxy the environment of the tests gives
                proxies: Some(Proxies::default()),
                ..CloudClientOptions::default()
            },
        )
    }
}

/// Checks the connection's signature, then answers each event it sends
#[allow(clippy::result_large_err)]
async fn serve(
    stream: TcpStream,
    state: Arc<Mutex<State>>,
    mut unreachable: watch::Receiver<bool>,
) {
    let public_key = PublicKey::load(&fixture("public-runner-key.pem")).expect("a test key");
    let mut connection = Connection {
        is_open: true,
        ..Connection::default()
    };
    let shared = state.clone();
    let handshake =
        tokio_tungstenite::accept_hdr_async(stream, |request: &Request, response: Response| {
            let header = |name: &str| {
                request
                    .headers()
                    .get(name)
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or_default()
                    .to_owned()
            };
            connection.path = request.uri().path().to_owned();
            connection.device = header("x-id");
            let message = format!(
                "{}-{}-{}",
                header("x-id"),
                header("x-request-id"),
                header("x-timestamp")
            );
            let age = chrono::Utc::now().timestamp() as f64
                - header("x-timestamp").parse::<f64>().unwrap_or(0.0);
            if public_key.verify(message.as_bytes(), &header("x-signature"))
                && (-2.0..300.0).contains(&age)
            {
                Ok(response)
            } else {
                shared.lock().unwrap().refused_handshakes += 1;
                let mut refusal = ErrorResponse::new(None);
                *refusal.status_mut() = tokio_tungstenite::tungstenite::http::StatusCode::FORBIDDEN;
                Err(refusal)
            }
        });
    let Ok(mut websocket) = handshake.await else {
        return;
    };
    let index = {
        let mut state = state.lock().unwrap();
        state.connections.push(connection);
        state.connections.len() - 1
    };
    loop {
        let message = tokio::select! {
            message = websocket.next() => message,
            _ = unreachable.wait_for(|is_unreachable| *is_unreachable) => break,
        };
        let Some(Ok(message)) = message else { break };
        let Message::Text(frame) = message else {
            continue;
        };
        let event: Value = serde_json::from_str(&frame).expect("an event");
        let replies = {
            let mut state = state.lock().unwrap();
            state.connections[index].frames.push(frame.to_string());
            state.connections[index].events.push(event.clone());
            if std::mem::take(&mut state.should_drop_next) {
                break;
            }
            if state.is_silent {
                continue;
            }
            let name = event["name"].as_str().unwrap_or_default();
            let reply = if state.rejected_event_names.iter().any(|n| n == name) {
                json!({"status": "error", "detail": format!("'{name}' events are rejected"), "id": event["id"]})
            } else {
                json!({"status": "success", "data": event["data"], "id": event["id"]})
            };
            let mut replies = vec![reply.to_string()];
            if state.should_chatter {
                replies.splice(
                    0..0,
                    [r#"{"id": "other"}"#.to_owned(), "not json".to_owned()],
                );
            }
            replies
        };
        for reply in replies {
            if websocket.send(Message::text(reply)).await.is_err() {
                break;
            }
        }
    }
    state.lock().unwrap().connections[index].is_open = false;
}
