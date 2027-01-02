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

//! The link that a device opens to its cloud, on which the cloud asks as over HTTP

use std::time::Duration;

use axum::http::HeaderMap;
use futures_util::{SinkExt, StreamExt};
use qrace_runner::http::Api;
use qrace_runner::libs::crypto::KeyPair;
use qrace_runner::services::access;
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use uuid::Uuid;

use crate::utils::cloud::private_key;
use crate::utils::runner;
use crate::utils::runner::{TestApi, cloud_user, uuid4};

/// The cloud's end of a link
struct Cloud {
    websocket: WebSocketStream<TcpStream>,
    path: String,
    device: String,
    headers: HeaderMap,
}

/// What came back on the link
struct Answer {
    head: Value,
    body: Vec<u8>,
}

impl Cloud {
    /// Waits for a device to open a link, and tells no version, as older clouds
    async fn accept(listener: &TcpListener) -> Self {
        Self::accept_as(listener, None).await
    }

    /// Waits for a device to open a link, and tells it a version
    async fn accept_as(listener: &TcpListener, version: Option<&str>) -> Self {
        let (stream, _) = listener.accept().await.unwrap();
        let (mut path, mut device) = (String::new(), String::new());
        let mut headers = HeaderMap::new();
        #[allow(clippy::result_large_err)]
        let look = |request: &Request, mut response: Response| {
            path = request.uri().path().to_owned();
            device = request.headers()["x-id"].to_str().unwrap().to_owned();
            headers.clone_from(request.headers());
            assert!(request.headers().contains_key("x-signature"));
            assert_eq!(
                request.headers()["x-qrace-version"],
                env!("CARGO_PKG_VERSION")
            );
            if let Some(version) = version {
                let version = version.parse().unwrap();
                response.headers_mut().insert("x-qrace-version", version);
            }
            Ok(response)
        };
        let websocket = tokio_tungstenite::accept_hdr_async(stream, look)
            .await
            .unwrap();
        Self {
            websocket,
            path,
            device,
            headers,
        }
    }

    /// Sends the head of a request, and gives its id
    async fn begin(&mut self, method: &str, path: &str, headers: &[(String, String)]) -> Uuid {
        let id = Uuid::new_v4();
        let headers: serde_json::Map<_, _> = headers
            .iter()
            .map(|(name, value)| (name.clone(), json!(value)))
            .collect();
        let head = json!({"id": id, "method": method, "path": path, "headers": headers});
        self.send(Message::text(head.to_string())).await;
        id
    }

    async fn send_piece(&mut self, id: Uuid, piece: &[u8]) {
        self.send(Message::binary([id.as_bytes(), piece].concat()))
            .await;
    }

    async fn send(&mut self, message: Message) {
        self.websocket.send(message).await.unwrap();
    }

    /// Reads until the answers of this many requests are whole, and gives them by id
    async fn read(&mut self, count: usize) -> Vec<(Uuid, Answer)> {
        let mut begun: Vec<(Uuid, Answer)> = Vec::new();
        let mut ended = 0;
        while ended < count {
            let message = tokio::time::timeout(Duration::from_secs(20), self.websocket.next());
            match message.await.expect("an answer").unwrap().unwrap() {
                Message::Text(text) => {
                    let head: Value = serde_json::from_str(&text).unwrap();
                    let id = head["id"].as_str().unwrap().parse().unwrap();
                    begun.push((
                        id,
                        Answer {
                            head,
                            body: Vec::new(),
                        },
                    ));
                }
                Message::Binary(bytes) => {
                    let id = Uuid::from_slice(&bytes[..16]).unwrap();
                    let answer = begun.iter_mut().find(|(known, _)| *known == id);
                    answer.unwrap().1.body.extend_from_slice(&bytes[16..]);
                    ended += usize::from(bytes.len() == 16);
                }
                _ => {}
            }
        }
        begun
    }

    async fn ask(&mut self, method: &str, path: &str, headers: &[(String, String)]) -> Answer {
        let id = self.begin(method, path, headers).await;
        self.send_piece(id, &[]).await;
        self.read(1).await.remove(0).1
    }
}

/// An API whose first device is shared by a cloud, the cloud's port, and the task of the link
async fn start_linked() -> (TestApi, TcpListener, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/api/v1/", listener.local_addr().unwrap());
    let api = TestApi::with(0, |_| vec![("CLOUD_URL", url)]).await;
    let link = Api::start(&api.devices).await.unwrap().links().remove(0);
    let task = tokio::spawn(link.keep_open(api.router.clone()));
    (api, listener, task)
}

#[tokio::test]
async fn a_cloud_asks_what_cloud_may_and_nobody_else() {
    let (api, listener, link) = start_linked().await;
    let mut cloud = Cloud::accept(&listener).await;
    let path = format!("/{}/bookings/config", api.device);

    let signed = cloud
        .ask("GET", &path, &cloud_user(&uuid4()).headers("GET", &path))
        .await;
    let unsigned = cloud
        .ask("GET", &format!("/{}/jobs", api.device), &[])
        .await;

    assert_eq!(cloud.path, format!("/api/v1/devices/links/{}", api.device));
    assert_eq!(cloud.device, api.device);
    assert_eq!(signed.head["status"], 200);
    assert_eq!(signed.head["headers"]["content-type"], "application/json");
    assert!(serde_json::from_slice::<Value>(&signed.body).is_ok());
    assert_eq!(unsigned.head["status"], 401);
    link.abort();
}

#[tokio::test]
async fn a_link_tells_the_public_key_for_jobs_signed_with_that_of_the_runner() {
    let (api, listener, link) = start_linked().await;
    let without = Cloud::accept(&listener).await.headers;
    link.abort();
    let pair = KeyPair::generate();
    let started = Api::start(&api.devices).await.unwrap();
    let link = started.with_job_keys(&pair).links().remove(0);
    let link = tokio::spawn(link.keep_open(api.router.clone()));
    let headers = Cloud::accept(&listener).await.headers;
    link.abort();

    assert!(!without.contains_key("x-qrace-job-key"));
    let read = |name: &str| headers[name].to_str().unwrap();
    assert_eq!(read("x-qrace-job-key"), pair.public());
    let signed = ["x-id", "x-request-id", "x-timestamp", "x-qrace-job-key"].map(read);
    let signature = read("x-qrace-job-key-signature");
    let key = private_key("private-runner-key.pem").public_key();
    assert!(key.verify(signed.join("-").as_bytes(), signature));
}

#[tokio::test]
async fn requests_whose_pieces_are_mixed_are_told_apart() {
    let (api, listener, link) = start_linked().await;
    let mut cloud = Cloud::accept(&listener).await;
    let path = format!("/{}/token", api.device);
    let users = [uuid4(), uuid4()];
    let mut asked = Vec::new();
    for user in &users {
        let mut headers = cloud_user(user).headers("POST", &path);
        headers.push(("content-type".to_owned(), "application/json".to_owned()));
        let id = cloud.begin("POST", &path, &headers).await;
        let body = json!({"user_id": user, "job_id": uuid4()});
        asked.push((id, body.to_string().into_bytes(), user));
    }
    for part in 0..2 {
        for (id, body, _) in &asked {
            let middle = body.len() / 2;
            let piece = if part == 0 {
                &body[..middle]
            } else {
                &body[middle..]
            };
            cloud.send_piece(*id, piece).await;
        }
    }
    for (id, _, _) in &asked {
        cloud.send_piece(*id, &[]).await;
    }

    let answers = cloud.read(2).await;

    for (id, _, user) in &asked {
        let (_, answer) = answers.iter().find(|(known, _)| known == id).unwrap();
        let body: Value = serde_json::from_slice(&answer.body).unwrap();
        assert_eq!(answer.head["status"], 200);
        let token = runner::decrypt_token(body["access_token"].as_str().unwrap());
        let claims = access::tokens::decode(&token, runner::JWT_SECRET).unwrap();
        assert_eq!(&claims.user_id, *user);
    }
    link.abort();
}

#[tokio::test]
async fn a_cloud_of_any_version_is_answered() {
    let (api, listener, link) = start_linked().await;
    let path = format!("/{}/health", api.device);

    let mut cloud = Cloud::accept_as(&listener, Some("2026.12.0")).await;

    assert_eq!(cloud.ask("GET", &path, &[]).await.head["status"], 200);
    link.abort();
}

#[tokio::test]
async fn a_link_that_is_lost_is_opened_again() {
    let (api, listener, link) = start_linked().await;
    let mut first = Cloud::accept(&listener).await;
    first.send(Message::text("no request")).await;

    let mut second = Cloud::accept(&listener).await;
    let path = format!("/{}/health", api.device);

    assert_eq!(second.ask("GET", &path, &[]).await.head["status"], 200);
    link.abort();
}

#[tokio::test]
async fn the_events_go_to_the_cloud_and_only_encrypted_on_a_network() {
    let folder = tempfile::tempdir().unwrap();
    let read = |url: &str| {
        let extra = [("CLOUD_URL", url)];
        runner::settings(folder.path(), runner::DEVICES[0], "ws://unused:1", &extra)
    };
    let devices = read("https://cloud.example.com/api/v1");
    let settings = devices.default_device();

    assert_eq!(
        settings.cloud_events_endpoint().unwrap(),
        "wss://cloud.example.com/api/v1/devices/ws/system_test"
    );
    assert_eq!(
        settings.cloud_link_endpoint().unwrap(),
        "wss://cloud.example.com/api/v1/devices/links/system_test"
    );
    let refused = std::panic::catch_unwind(|| read("http://cloud.example.com/api/v1"));
    assert!(refused.is_err());
}
