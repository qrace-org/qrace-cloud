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

//! The runner of the device `loke`, as a cloud sees it.

use std::net::SocketAddr;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::Utc;
use futures_util::{FutureExt, SinkExt, StreamExt};
use qrace_cloud::libs::crypto::{JobKey, KeyPair};
use qrace_cloud::services::devices::CloudKey;
use rsa::pkcs8::DecodePublicKey;
use rsa::rand_core::OsRng;
use rsa::sha2::Sha256;
use rsa::{Oaep, RsaPublicKey};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::client::Request;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};
use uuid::Uuid;

/// The public key of the runner of every device here.
pub const PUBLIC_KEY: &str = include_str!("../fixtures/loke.pem");

/// A WebSocket that the runner has opened.
pub struct Socket(WebSocketStream<MaybeTlsStream<TcpStream>>);

impl Socket {
    /// Opens a WebSocket as the runner of a device does: `ws` for its events, or `links`.
    pub async fn open(cloud: SocketAddr, kind: &str, device: &str) -> Result<Self, Error> {
        let request = Self::sign_request(cloud, kind, device)?;
        Ok(Self(connect_async(request).await?.0))
    }

    /// Opens the link of a runner that tells its version, and gives the version that the cloud tells.
    pub async fn open_link_as(cloud: SocketAddr, device: &str, version: &str) -> (Self, String) {
        let mut request = Self::sign_request(cloud, "links", device).unwrap();
        let header = "x-qrace-version";
        let version = version.parse().unwrap();
        request.headers_mut().insert(header, version);
        let (socket, response) = connect_async(request).await.unwrap();
        let version = response.headers()[header].to_str().unwrap();
        (Self(socket), version.to_owned())
    }

    /// Opens the link of a device that the cloud has nothing to ask of yet, and waits until the cloud holds it.
    ///
    /// The handshake ends before that, and a request sent in between finds the device offline.
    pub async fn open_link(cloud: SocketAddr, device: &str) -> Self {
        let mut link = Self::open(cloud, "links", device).await.unwrap();
        link.0.send(Message::Ping(Vec::new().into())).await.unwrap();
        let answer = link.0.next().await.unwrap().unwrap();
        assert!(matches!(answer, Message::Pong(_)), "{answer:?}");
        link
    }

    /// Opens the link of a runner that tells its public key for encrypted jobs. It is registered with the key of a name.
    pub async fn open_link_with(cloud: SocketAddr, keys: &JobKeys, signer: &str) -> Self {
        Self::open_link_signing(cloud, keys, keys, signer).await
    }

    /// Opens a link as [`Socket::open_link_with`] does, but signs the public key of other keys than it tells.
    pub async fn open_link_signing(
        cloud: SocketAddr,
        keys: &JobKeys,
        signed: &JobKeys,
        signer: &str,
    ) -> Self {
        let mut request = Self::sign_request(cloud, "links", "loke").unwrap();
        let headers = request.headers_mut();
        let read = |name: &str| headers[name].to_str().unwrap().to_owned();
        let (id, timestamp) = (read("x-request-id"), read("x-timestamp"));
        let public = keys.0.public().as_str();
        let known = format!("loke-{id}-{timestamp}");
        for (name, value) in [
            ("x-signature", sign_as(signer, &known)),
            ("x-qrace-job-key", public.to_owned()),
            (
                "x-qrace-job-key-signature",
                sign_as(signer, &format!("{known}-{}", signed.0.public().as_str())),
            ),
        ] {
            headers.insert(name, value.parse().unwrap());
        }
        Self(connect_async(request).await.unwrap().0)
    }

    fn sign_request(cloud: SocketAddr, kind: &str, device: &str) -> Result<Request, Error> {
        let id = Uuid::new_v4().to_string();
        let timestamp = format!("{:.6}", Utc::now().timestamp_micros() as f64 / 1e6);
        let url = format!("ws://{cloud}/api/v1/devices/{kind}/{device}");
        let mut request = url.into_client_request()?;
        let signature = sign(&format!("{device}-{id}-{timestamp}"));
        for (name, value) in [
            ("x-id", device),
            ("x-request-id", &id),
            ("x-timestamp", &timestamp),
            ("x-signature", &signature),
        ] {
            request.headers_mut().insert(name, value.parse().unwrap());
        }
        Ok(request)
    }

    /// Sends an event, and gives the reply.
    pub async fn tell(&mut self, name: &str, data: Value) -> Value {
        let id = Uuid::new_v4().to_string();
        let event = json!({"id": id, "name": name, "data": data});
        let reply = self.send(&event.to_string()).await;
        assert_eq!(reply["id"], id);
        reply
    }

    pub async fn send(&mut self, text: &str) -> Value {
        self.0.send(Message::text(text)).await.unwrap();
        loop {
            if let Message::Text(text) = self.0.next().await.unwrap().unwrap() {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    /// Waits for the next whole request of a link.
    pub async fn read_request(&mut self) -> Asked {
        let mut asked = None;
        loop {
            match self.0.next().await.unwrap().unwrap() {
                Message::Text(text) => {
                    let head = serde_json::from_str(&text).unwrap();
                    let body = Vec::new();
                    asked = Some(Asked { head, body });
                }
                Message::Binary(bytes) if bytes.len() == 16 => return asked.unwrap(),
                Message::Binary(bytes) => asked.as_mut().unwrap().body.extend(&bytes[16..]),
                _ => {}
            }
        }
    }

    /// Answers a request of a link.
    pub async fn answer(&mut self, asked: &Asked, status: u16, body: &[u8]) {
        let id = asked.head["id"].as_str().unwrap();
        let headers = json!({"content-length": body.len().to_string()});
        let head = json!({"id": id, "status": status, "headers": headers});
        let id: Uuid = id.parse().unwrap();
        let whole = [id.as_bytes(), body].concat();
        let end = id.as_bytes().to_vec();
        for message in [
            Message::text(head.to_string()),
            Message::binary(whole),
            Message::binary(end),
        ] {
            self.0.send(message).await.unwrap();
        }
    }

    /// Begins to answer a request of a link with a file of the length.
    pub async fn begin_file(&mut self, asked: &Asked, length: usize) {
        let id = asked.head["id"].as_str().unwrap();
        let headers = json!({"content-length": length.to_string()});
        let head = json!({"id": id, "status": 200, "headers": headers});
        self.0.send(Message::text(head.to_string())).await.unwrap();
    }

    /// Sends a piece of a file that was begun. An empty one ends it.
    pub async fn send_piece(&mut self, asked: &Asked, piece: &[u8]) {
        let id: Uuid = asked.head["id"].as_str().unwrap().parse().unwrap();
        let message = Message::binary([id.as_bytes(), piece].concat());
        self.0.send(message).await.unwrap();
    }

    /// The next whole request of a link, if one is there already.
    pub async fn read_waiting_request(&mut self) -> Option<Asked> {
        let first = self.0.next().now_or_never()??.ok()?;
        let Message::Text(text) = first else {
            return None;
        };
        let head = serde_json::from_str(&text).unwrap();
        let mut body = Vec::new();
        while let Message::Binary(bytes) = self.0.next().await.unwrap().unwrap() {
            if bytes.len() == 16 {
                break;
            }
            body.extend(&bytes[16..]);
        }
        Some(Asked { head, body })
    }

    /// Whether the cloud has ended it.
    pub async fn is_closed(&mut self) -> bool {
        let wait = std::time::Duration::from_secs(5);
        let next = tokio::time::timeout(wait, self.0.next()).await;
        matches!(next, Ok(None | Some(Ok(Message::Close(_)) | Err(_))))
    }

    pub async fn close(mut self) {
        self.0.close(None).await.unwrap();
    }
}

/// What a runner opens the keys of encrypted jobs with, from one of its starts to the next.
pub struct JobKeys(KeyPair);

impl JobKeys {
    pub fn make() -> Self {
        Self(KeyPair::generate())
    }

    /// Opens the key of a job that the cloud gave in a request, if it is for these keys.
    pub fn open(&self, job_id: &str, asked: &Value) -> Option<JobKey> {
        let label = format!("the key of job {job_id} for its runner");
        let sealed = asked["sealed_key"].as_str()?;
        let is_told = asked["sealed_for"] == self.0.public().as_str();
        let key = self.0.open_key(sealed, &label).ok().filter(|_| is_told);
        key.map(|key| JobKey::new(job_id, key))
    }
}

/// Something that a cloud asks of a runner, over its link.
pub struct Asked {
    pub head: Value,
    pub body: Vec<u8>,
}

impl Asked {
    /// Its method and its path.
    pub fn what(&self) -> String {
        let part = |name: &str| self.head[name].as_str().unwrap().to_owned();
        format!("{} {}", part("method"), part("path"))
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    /// The file of the form that it has.
    pub fn read_form(&self) -> Value {
        let form = std::str::from_utf8(&self.body).unwrap();
        let (_, file) = form.split_once("\r\n\r\n").unwrap();
        serde_json::from_str(file.split("\r\n").next().unwrap()).unwrap()
    }
}

/// Signs a message as the runner does.
pub fn sign(message: &str) -> String {
    sign_as("loke", message)
}

/// Signs a message with the key of a name.
pub fn sign_as(name: &str, message: &str) -> String {
    // A key of a cloud signs as one of a runner does.
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let key = CloudKey::read(&folder.join(format!("{name}-key.pem"))).unwrap();
    key.sign(message)
}

/// Encrypts a token for the cloud, as only a runner does.
pub fn encrypt(token: &str) -> String {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/cloud-key.pem");
    let key = CloudKey::read_or_make(Path::new(file)).unwrap();
    let key = RsaPublicKey::from_public_key_pem(key.public_pem()).unwrap();
    let encrypted = key.encrypt(&mut OsRng, Oaep::new::<Sha256>(), token.as_bytes());
    STANDARD.encode(encrypted.unwrap())
}

/// What the runner tells of its device when it starts.
pub fn describe_device(name: &str) -> Value {
    json!({
        "name": name,
        "version": "1.2.3",
        "description": "A chip",
        "number_of_qubits": 2,
        "qubit_ids": ["q0", "q1"],
        "is_online": true,
        "is_simulator": true,
        "basis_gates": ["x", "cz"],
        "coupling_map": [[0, 1]],
        "coordinates": [[0, 0], [1, 0]],
        "coupling_dict": {"u0": ["q0", "q1"]},
        "characterized": true,
        "open_pulse": false,
        "meas_map": [[0, 1]],
        "last_online": null,
        "what_a_later_runner_tells": 7,
    })
}
