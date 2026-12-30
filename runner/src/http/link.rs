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

//! The link to a cloud: a websocket that the device opens, on which the cloud sends it requests, so
//! that the laboratory opens no port
//!
//! The requests are those that the cloud sends over HTTP, signed as the cloud signs them, and the API answers them
//! by the same rules. On the websocket, a text message is the head of a request, or of its answer:
//!
//! ```json
//! {"id": "<uuid>", "method": "GET", "path": "/loke/jobs/<job id>", "headers": {"x-qrace-user-id": "…"}}
//! {"id": "<uuid>", "status": 200, "headers": {"content-type": "application/json"}}
//! ```
//!
//! Its body follows in binary messages, each the 16 bytes of the id and then a piece. One without a
//! piece ends the body. The messages of several requests may be mixed.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::Request;
use axum::response::Response;
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tower::ServiceExt;
use uuid::Uuid;

use crate::http::server::LINK_LOG;
use crate::libs::cloud::{CloudClient, Message, WsError};

const FIRST_DELAY: Duration = Duration::from_secs(1);
const PING_INTERVAL: Duration = Duration::from_secs(20);
/// How long the cloud may say nothing: it answers each ping
const MAX_SILENCE: Duration = Duration::from_secs(60);
/// The most of a body in one message, so that a long one lets others through
const MAX_PIECE: usize = 64 * 1024;
/// The messages that wait to be sent, which a cloud that reads slowly holds back
const WAITING_MESSAGES: usize = 16;
const ID_LENGTH: usize = 16;
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A device's link to its cloud
pub struct Link {
    client: CloudClient,
    max_delay: Duration,
}

/// What comes before the body of a request.
#[derive(Debug, Deserialize)]
struct RequestHead {
    id: Uuid,
    method: String,
    /// with the query
    path: String,
    #[serde(default)]
    headers: BTreeMap<String, String>,
}

/// What goes before the body of an answer.
#[derive(Debug, Serialize)]
struct AnswerHead {
    id: Uuid,
    status: u16,
    headers: BTreeMap<String, String>,
}

impl Link {
    /// The link that a client opens, which waits for up to `max_delay` before it opens it again
    pub(crate) fn new(client: CloudClient, max_delay: Duration) -> Self {
        Self { client, max_delay }
    }

    /// Keeps the link open for as long as this is awaited, and has the API answer its requests
    pub async fn keep_open(self, api: Router) {
        let device = self.client.device();
        let mut delay = FIRST_DELAY;
        loop {
            match self.client.connect().await {
                Ok((websocket, version)) => {
                    tracing::info!(target: LINK_LOG, "{device} is linked to its cloud");
                    check_version(device, version.as_deref());
                    let opened = Instant::now();
                    let reason = serve_link(websocket, &api).await;
                    tracing::warn!(target: LINK_LOG, "{device} lost the link to its cloud: {reason}");
                    if opened.elapsed() > MAX_SILENCE {
                        delay = FIRST_DELAY;
                    }
                }
                Err(error) => {
                    tracing::warn!(target: LINK_LOG, "{device} cannot be linked to its cloud: {error}")
                }
            }
            tokio::time::sleep(delay.min(self.max_delay)).await;
            delay *= 2;
            delay = delay.min(self.max_delay);
        }
    }
}

/// Logs that the cloud is of a version that may not work with this one. An older cloud tells none
fn check_version(device: &str, cloud: Option<&str>) {
    if let Some(cloud) = cloud
        && !is_compatible(VERSION, cloud)
    {
        tracing::warn!(
            target: LINK_LOG,
            "the cloud of {device} is {cloud} and this runner is {VERSION}: install the same minor version of both"
        );
    }
}

/// Whether a runner and a cloud of these versions work together: those of the same year and minor version do
fn is_compatible(runner: &str, cloud: &str) -> bool {
    runner.split('.').take(2).eq(cloud.split('.').take(2))
}

/// Answers the requests of a websocket until it ends, and gives why it did
async fn serve_link(
    websocket: impl Stream<Item = Result<Message, WsError>> + Sink<Message, Error = WsError>,
    api: &Router,
) -> String {
    let (sink, stream) = websocket.split();
    let (sender, receiver) = mpsc::channel(WAITING_MESSAGES);
    // side by side: were one to wait for the other, a long body each way would stop both
    tokio::select! {
        reason = send_messages(sink, receiver) => reason,
        reason = take_requests(stream, api, sender) => reason,
    }
}

/// Sends what is to be sent, and a ping now and then
async fn send_messages(
    mut sink: impl Sink<Message, Error = WsError> + Unpin,
    mut messages: mpsc::Receiver<Message>,
) -> String {
    let mut pings = tokio::time::interval(PING_INTERVAL);
    loop {
        let message = tokio::select! {
            message = messages.recv() => match message {
                Some(message) => message,
                None => return "it was closed here".to_owned(),
            },
            _ = pings.tick() => Message::Ping(Bytes::new()),
        };
        if let Err(error) = sink.send(message).await {
            return error.to_string();
        }
    }
}

/// Puts together the requests that come, and answers each in a task of its own
async fn take_requests(
    mut stream: impl Stream<Item = Result<Message, WsError>> + Unpin,
    api: &Router,
    answers: mpsc::Sender<Message>,
) -> String {
    let mut begun: HashMap<Uuid, (RequestHead, Vec<u8>)> = HashMap::new();
    loop {
        let message = match tokio::time::timeout(MAX_SILENCE, stream.next()).await {
            Err(_) => return "the cloud is silent".to_owned(),
            Ok(None) => return "the cloud closed it".to_owned(),
            Ok(Some(Err(error))) => return error.to_string(),
            Ok(Some(Ok(message))) => message,
        };
        match message {
            Message::Text(text) => match serde_json::from_str::<RequestHead>(&text) {
                Ok(head) => {
                    begun.insert(head.id, (head, Vec::new()));
                }
                Err(error) => return format!("the cloud sent no request: {error}"),
            },
            Message::Binary(bytes) => {
                let Some((id, piece)) = split_piece(&bytes) else {
                    return "the cloud sent a piece of nothing".to_owned();
                };
                if !piece.is_empty() {
                    if let Some((_, body)) = begun.get_mut(&id) {
                        body.extend_from_slice(piece);
                    }
                } else if let Some((head, body)) = begun.remove(&id) {
                    tokio::spawn(answer(api.clone(), head, body, answers.clone()));
                }
            }
            _ => {}
        }
    }
}

/// Has the API answer a request, and sends what it answers. A link that is lost meanwhile takes the
/// answer with it: the cloud asks again
async fn answer(api: Router, head: RequestHead, body: Vec<u8>, answers: mpsc::Sender<Message>) {
    let id = head.id;
    let response = match build_request(head, body) {
        Ok(request) => match api.oneshot(request).await {
            Ok(response) => response,
            Err(never) => match never {},
        },
        Err(error) => {
            tracing::error!("the cloud's request cannot be read: {error}");
            let mut response = Response::new(Body::empty());
            *response.status_mut() = axum::http::StatusCode::BAD_REQUEST;
            response
        }
    };
    let _ = send_answer(id, response, &answers).await;
}

/// The request, as if it had come over HTTP.
fn build_request(head: RequestHead, body: Vec<u8>) -> Result<Request<Body>, axum::http::Error> {
    let mut request = Request::builder()
        .method(head.method.as_str())
        .uri(head.path);
    for (name, value) in head.headers {
        request = request.header(name, value);
    }
    request.body(Body::from(body))
}

/// Sends an answer, its body piece by piece as it is read
async fn send_answer(
    id: Uuid,
    response: Response,
    answers: &mpsc::Sender<Message>,
) -> Result<(), mpsc::error::SendError<Message>> {
    let (parts, body) = response.into_parts();
    let headers = parts.headers.iter().filter_map(|(name, value)| {
        let value = value.to_str().ok()?;
        Some((name.to_string(), value.to_owned()))
    });
    let head = AnswerHead {
        id,
        status: parts.status.as_u16(),
        headers: headers.collect(),
    };
    let head = serde_json::to_string(&head).expect("a head is plain data");
    answers.send(Message::text(head)).await?;
    let mut pieces = body.into_data_stream();
    while let Some(piece) = pieces.next().await {
        let Ok(piece) = piece else {
            // without its end, the cloud does not take a part of a file for the whole
            tracing::error!("an answer to the cloud broke off");
            return Ok(());
        };
        for piece in piece.chunks(MAX_PIECE) {
            answers.send(join_piece(id, piece)).await?;
        }
    }
    answers.send(join_piece(id, &[])).await
}

/// The message with a piece of a body.
fn join_piece(id: Uuid, piece: &[u8]) -> Message {
    Message::binary([id.as_bytes(), piece].concat())
}

/// The id and the piece in a message, or none if it is too short for an id.
fn split_piece(message: &[u8]) -> Option<(Uuid, &[u8])> {
    let (id, piece) = message.split_at_checked(ID_LENGTH)?;
    Some((Uuid::from_slice(id).ok()?, piece))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_versions_of_the_same_year_and_minor_version_work_together() {
        for (cloud, is_expected) in [
            ("2027.1.0", true),
            ("2027.1.3-rc.1", true),
            ("2027.2.0", false),
            ("2027.10.0", false),
            ("2028.1.0", false),
            ("", false),
        ] {
            assert_eq!(is_compatible("2027.1.0", cloud), is_expected, "{cloud}");
        }
    }
}
