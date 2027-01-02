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

//! The links that runners open, on which a cloud asks something of their devices.
//!
//! On a link, a text message is the head of a request, or of its answer:
//!
//! ```json
//! {"id": "<uuid>", "method": "GET", "path": "/loke/jobs/<job id>", "headers": {"x-qrace-user-id": "…"}}
//! {"id": "<uuid>", "status": 200, "headers": {"content-type": "application/json"}}
//! ```
//!
//! Its body follows in binary messages, each the 16 bytes of the id and then a piece. One without a piece ends the body.
//! The messages of several requests may be mixed.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket};
use chrono::Utc;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::libs::crypto::PublicKey;
use crate::services::devices::error::{DeviceError, make_line};
use crate::services::devices::fault::Fault;
use crate::services::devices::keys::CloudKey;

/// How long a runner may say nothing: it sends a ping every 20 seconds.
const MAX_SILENCE: Duration = Duration::from_secs(60);
/// How long a runner may take to begin its answer once it has the whole request, and then for each piece.
const MAX_WAIT: Duration = Duration::from_secs(20);
/// How long a request may take to go out.
const MAX_SENDING: Duration = Duration::from_secs(600);
/// How long the one who asked may take for a piece, while which the link stands still.
const MAX_READING: Duration = Duration::from_secs(10);
/// The most of a body in one message, so that a long one lets others through.
const MAX_PIECE: usize = 64 * 1024;
/// The messages that wait to be sent, or to be read.
const WAITING_MESSAGES: usize = 16;
/// The longest answer that is held in memory, unless a longer one is expected.
const MAX_TEXT: usize = 16 * 1024 * 1024;
const ID_LENGTH: usize = 16;

/// Whom a cloud asks for.
#[derive(Debug, Clone, Default)]
pub struct Asker {
    /// The id of the user. Empty for the cloud itself.
    pub user_id: String,
    pub is_admin: bool,
    /// Whether the user may calibrate the device, in a request that needs it. A runner from before it was known refuses such a
    /// request.
    pub is_calibrator: bool,
}

/// What a cloud asks of a device.
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// As in HTTP.
    pub method: &'static str,
    /// The path below the device's name, as `/jobs`, and the query after it, if any.
    pub path: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

/// What a device answers, whose body is read as it comes.
#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    /// The longest body that is held in memory.
    max_length: usize,
    parts: mpsc::Receiver<Part>,
}

/// The links that are open now.
#[derive(Debug)]
pub struct Links {
    key: CloudKey,
    /// By device, the newest last. A runner that was restarted opens one before the old one is known to be lost.
    open: Mutex<HashMap<String, Vec<Arc<Link>>>>,
    /// How many have been opened so far.
    opened: AtomicU64,
}

/// What a runner encrypts the jobs of encrypted projects with, as it told when it opened its link.
#[derive(Debug, Clone)]
pub struct RunnerKey {
    /// It makes the pair anew whenever it starts.
    pub public: PublicKey,
    /// Of the key with which it is registered, which has signed the other.
    pub fingerprint: String,
}

/// A WebSocket to a runner, as those who ask something use it.
#[derive(Debug)]
struct Link {
    runner: Option<RunnerKey>,
    messages: mpsc::Sender<Message>,
    /// Who waits for the answers, by the ids of the requests. None once the link is lost.
    waiting: Mutex<Option<HashMap<Uuid, mpsc::Sender<Part>>>>,
}

/// A part of an answer.
#[derive(Debug)]
enum Part {
    Head(AnswerHead),
    Piece(Bytes),
    End,
}

/// What goes before the body of a request.
#[derive(Debug, Serialize)]
struct RequestHead {
    id: Uuid,
    method: &'static str,
    path: String,
    headers: BTreeMap<String, String>,
}

/// What comes before the body of an answer.
#[derive(Debug, Deserialize)]
struct AnswerHead {
    id: Uuid,
    status: u16,
    #[serde(default)]
    headers: BTreeMap<String, String>,
}

impl Request {
    /// A request without a body.
    #[must_use]
    pub fn new(method: &'static str, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            ..Self::default()
        }
    }

    /// The same request, with a body of JSON.
    #[must_use]
    pub fn with_json(mut self, value: &impl Serialize) -> Self {
        self.body = serde_json::to_vec(value).expect("what a cloud asks is plain data");
        self.with_header("content-type", "application/json")
    }

    /// The same request, with one more header, whose name is in lower case.
    #[must_use]
    pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.insert(name.to_owned(), value.into());
        self
    }
}

impl Answer {
    /// The same answer, of which a body of so many bytes is held in memory.
    #[must_use]
    pub fn with_max_length(mut self, bytes: usize) -> Self {
        self.max_length = bytes;
        self
    }

    /// The length of the whole body in bytes, as the device says it before it sends it.
    ///
    /// # Errors
    ///
    /// Fails if it does not say it.
    pub fn read_length(&self) -> Result<usize, DeviceError> {
        let length = self.headers.get("content-length");
        let length = length.and_then(|length| length.parse().ok());
        length.ok_or_else(|| DeviceError::Unreadable("it does not say its length".to_owned()))
    }

    /// Waits for the next piece of the body. None once it is whole.
    ///
    /// # Errors
    ///
    /// Fails if the answer breaks off, so that a part is not taken for the whole.
    pub async fn read_piece(&mut self) -> Result<Option<Bytes>, DeviceError> {
        match tokio::time::timeout(MAX_WAIT, self.parts.recv()).await {
            Err(_) => Err(DeviceError::Silent),
            Ok(Some(Part::Piece(piece))) => Ok(Some(piece)),
            Ok(Some(Part::End)) => Ok(None),
            Ok(Some(Part::Head(_)) | None) => Err(DeviceError::Lost),
        }
    }

    /// Reads the whole body as JSON.
    ///
    /// # Errors
    ///
    /// Fails if the device refused what it was asked, or if the answer breaks off or is something else.
    pub async fn read_json<T: DeserializeOwned>(self) -> Result<T, DeviceError> {
        let body = self.read_success().await?;
        serde_json::from_slice(&body).map_err(DeviceError::unreadable)
    }

    /// Reads the whole body, of a device that did what it was asked.
    ///
    /// # Errors
    ///
    /// Fails if it refused, or if the answer breaks off.
    pub async fn read_success(mut self) -> Result<Vec<u8>, DeviceError> {
        let mut body = Vec::new();
        while let Some(piece) = self.read_piece().await? {
            if body.len() + piece.len() > self.max_length {
                return Err(DeviceError::Unreadable("it is too long".to_owned()));
            }
            body.extend_from_slice(&piece);
        }
        if (200..300).contains(&self.status) {
            return Ok(body);
        }
        Err(DeviceError::Refused {
            status: self.status,
            fault: read_fault(&body),
        })
    }
}

impl Links {
    /// No links yet, for a cloud that signs with this key.
    #[must_use]
    pub fn new(key: CloudKey) -> Self {
        Self {
            key,
            open: Mutex::default(),
            opened: AtomicU64::default(),
        }
    }

    /// How many links have been opened so far. While it is the same, each runner has the key that it had.
    #[must_use]
    pub fn count_opened(&self) -> u64 {
        self.opened.load(Ordering::SeqCst)
    }

    /// The key of the runner of a device for the jobs of encrypted projects, if it has a link and told one.
    #[must_use]
    pub fn find_runner(&self, device: &str) -> Option<RunnerKey> {
        self.find(device)?.runner.clone()
    }

    /// The key of the cloud.
    #[must_use]
    pub fn key(&self) -> &CloudKey {
        &self.key
    }

    /// Whether a device has a link now.
    #[must_use]
    pub fn is_open(&self, device: &str) -> bool {
        lock(&self.open).contains_key(device)
    }

    /// Asks something of a device, and waits until it begins to answer.
    ///
    /// # Errors
    ///
    /// Fails if the device has no link, loses it, or takes too long. In the last two cases it may have done what it was
    /// asked.
    pub async fn ask(
        &self,
        device: &str,
        asker: &Asker,
        request: Request,
    ) -> Result<Answer, DeviceError> {
        let Some(link) = self.find(device) else {
            return Err(DeviceError::Unavailable(device.to_owned()));
        };
        let id = Uuid::new_v4();
        let Some(mut parts) = link.expect_answer(id) else {
            return Err(DeviceError::Unavailable(device.to_owned()));
        };
        let path = format!("/{device}{}", request.path);
        let mut headers = request.headers;
        headers.extend(sign(&self.key, asker, request.method, &path));
        let head = RequestHead {
            id,
            method: request.method,
            path,
            headers,
        };
        // In a task of its own, so that it is sent whole even if the one who asked does not wait.
        let sending = tokio::spawn(send_request(link.messages.clone(), head, request.body));
        let wait = async {
            // However that ended, the answer says it.
            let _ = tokio::time::timeout(MAX_SENDING, sending).await;
            tokio::time::sleep(MAX_WAIT).await;
        };
        tokio::select! {
            part = parts.recv() => match part {
                Some(Part::Head(head)) => Ok(Answer {
                    status: head.status,
                    headers: head.headers,
                    max_length: MAX_TEXT,
                    parts,
                }),
                _ => Err(DeviceError::Lost),
            },
            () = wait => Err(DeviceError::Silent),
        }
    }

    /// Keeps a link that the runner of a device has opened, until it ends or `until` does, and gives why it did.
    pub async fn keep(
        &self,
        device: &str,
        runner: Option<RunnerKey>,
        socket: WebSocket,
        until: impl Future<Output = String>,
    ) -> String {
        let (sink, stream) = socket.split();
        let (messages, to_send) = mpsc::channel(WAITING_MESSAGES);
        let link = Arc::new(Link {
            runner,
            messages,
            waiting: Mutex::new(Some(HashMap::new())),
        });
        lock(&self.open)
            .entry(device.to_owned())
            .or_default()
            .push(link.clone());
        self.opened.fetch_add(1, Ordering::SeqCst);
        // Side by side: were one to wait for the other, a long body each way would stop both.
        let reason = tokio::select! {
            reason = send_messages(sink, to_send) => reason,
            reason = take_answers(stream, &link) => reason,
            reason = until => reason,
        };
        // Those who wait are told so, as their channels close.
        lock(&link.waiting).take();
        let mut open = lock(&self.open);
        if let Some(links) = open.get_mut(device) {
            links.retain(|other| !Arc::ptr_eq(other, &link));
            if links.is_empty() {
                open.remove(device);
            }
        }
        reason
    }

    /// The newest link of a device.
    fn find(&self, device: &str) -> Option<Arc<Link>> {
        lock(&self.open).get(device)?.last().cloned()
    }
}

impl Link {
    /// Gives where the parts of an answer will come out, unless the link is lost.
    fn expect_answer(&self, id: Uuid) -> Option<mpsc::Receiver<Part>> {
        let (sender, parts) = mpsc::channel(WAITING_MESSAGES);
        lock(&self.waiting).as_mut()?.insert(id, sender);
        Some(parts)
    }

    /// Hands a part to the one who waits for it. One who has gone is forgotten.
    async fn hand_over(&self, id: Uuid, part: Part) {
        let is_end = matches!(part, Part::End);
        let sender = lock(&self.waiting)
            .as_ref()
            .and_then(|waiting| waiting.get(&id).cloned());
        let Some(sender) = sender else { return };
        let is_gone = sender.send_timeout(part, MAX_READING).await.is_err();
        if (is_end || is_gone)
            && let Some(waiting) = lock(&self.waiting).as_mut()
        {
            waiting.remove(&id);
        }
    }
}

/// Sends messages in their order, until the link is lost, and gives why it was.
async fn send_messages(
    mut sink: SplitSink<WebSocket, Message>,
    mut messages: mpsc::Receiver<Message>,
) -> String {
    while let Some(message) = messages.recv().await {
        if let Err(error) = sink.send(message).await {
            return error.to_string();
        }
    }
    "it was closed here".to_owned()
}

/// Hands answers to those who wait for them, until the link is lost, and gives why it was.
async fn take_answers(mut stream: SplitStream<WebSocket>, link: &Link) -> String {
    loop {
        let message = match tokio::time::timeout(MAX_SILENCE, stream.next()).await {
            Err(_) => return "the runner is silent".to_owned(),
            Ok(None | Some(Ok(Message::Close(_)))) => return "the runner closed it".to_owned(),
            Ok(Some(Err(error))) => return error.to_string(),
            Ok(Some(Ok(message))) => message,
        };
        match message {
            Message::Text(text) => match serde_json::from_str::<AnswerHead>(&text) {
                Ok(head) => link.hand_over(head.id, Part::Head(head)).await,
                Err(error) => return format!("the runner sent no answer: {error}"),
            },
            Message::Binary(bytes) => {
                let Some(id) = bytes.get(..ID_LENGTH) else {
                    return "the runner sent a piece of nothing".to_owned();
                };
                let id = Uuid::from_slice(id).expect("an id has 16 bytes");
                let piece = bytes.slice(ID_LENGTH..);
                let part = if piece.is_empty() {
                    Part::End
                } else {
                    Part::Piece(piece)
                };
                link.hand_over(id, part).await;
            }
            _ => {}
        }
    }
}

/// Sends a request, its body piece by piece. A link that is lost meanwhile ends it.
async fn send_request(messages: mpsc::Sender<Message>, head: RequestHead, body: Vec<u8>) {
    let id = head.id;
    let head = serde_json::to_string(&head).expect("a head is plain data");
    if messages.send(Message::Text(head.into())).await.is_err() {
        return;
    }
    let end: &[u8] = &[];
    for piece in body.chunks(MAX_PIECE).chain([end]) {
        let message = Message::Binary([id.as_bytes(), piece].concat().into());
        if messages.send(message).await.is_err() {
            return;
        }
    }
}

/// The headers by which a runner knows that a request is this cloud's, and for whom.
fn sign(key: &CloudKey, asker: &Asker, method: &str, path: &str) -> BTreeMap<String, String> {
    let path = path.split('?').next().unwrap_or_default();
    let id = Uuid::new_v4().to_string();
    let timestamp = format!("{:.6}", Utc::now().timestamp_micros() as f64 / 1e6);
    let user_id = &asker.user_id;
    let is_admin = if asker.is_admin { "True" } else { "" };
    let calibrator = if asker.is_calibrator { "|True" } else { "" };
    let signature = key.sign(&format!(
        "{user_id}|{id}|{timestamp}|{is_admin}|{method}|{path}{calibrator}"
    ));
    let mut headers = BTreeMap::from([
        ("x-qrace-user-id".to_owned(), user_id.clone()),
        ("x-qrace-request-id".to_owned(), id),
        ("x-qrace-timestamp".to_owned(), timestamp),
        ("x-qrace-signature".to_owned(), signature),
    ]);
    if asker.is_admin {
        headers.insert("x-qrace-is-admin".to_owned(), is_admin.to_owned());
    }
    if asker.is_calibrator {
        headers.insert("x-qrace-is-calibrator".to_owned(), "True".to_owned());
    }
    headers
}

/// What a runner says is wrong, as its errors do in `detail`.
fn read_fault(body: &[u8]) -> Fault {
    let mut body: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    let mut fault = match body.get_mut("detail").map(serde_json::Value::take) {
        Some(serde_json::Value::String(detail)) => Fault::from(detail),
        // One about a circuit is an object, and says where in it.
        Some(detail) => {
            Fault::deserialize(&detail).unwrap_or_else(|_| Fault::from(detail.to_string()))
        }
        None => Fault::from("the device refused it".to_owned()),
    };
    fault.message = make_line(&fault.message);
    fault
}

/// Takes a lock that nobody holds for long.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().expect("no holder of the lock panics")
}
