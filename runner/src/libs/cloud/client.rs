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

//! The websocket client of a device's events

use std::fmt::Display;
use std::time::Duration;

use futures_util::stream::SplitSink;
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use serde_json::Value;
use tokio::sync::{Mutex, MutexGuard, mpsc};
use tokio::time::{Instant, MissedTickBehavior, timeout};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::client::Request;
use tokio_tungstenite::tungstenite::http::{HeaderValue, Uri};
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, client_async_tls};

use crate::libs::cloud::PrivateKey;
use crate::libs::cloud::proxy::{self, Proxies};
use crate::libs::config::DeviceSettings;
use crate::libs::config::pyjson::float_repr;

const PING_INTERVAL: Duration = Duration::from_secs(20);
/// the header with which the runner and a cloud tell each other their versions
const VERSION_HEADER: &str = "x-qrace-version";
/// the header with the public key that the cloud encrypts the keys of jobs for
const JOB_KEY_HEADER: &str = "x-qrace-job-key";
/// the header with the signature of that key, and of what tells this websocket from others
const JOB_KEY_SIGNATURE_HEADER: &str = "x-qrace-job-key-signature";
/// the seconds before the first reconnection, unless the most between them is less
const FIRST_RECONNECTION_DELAY: f64 = 1.0;

/// Why the cloud did not take an event
#[derive(Debug, thiserror::Error)]
pub enum CloudError {
    #[error("{0}")]
    Rejected(String),
    #[error("{0}")]
    Timeout(String),
}

/// How the client waits and retries
#[derive(Debug, Clone)]
pub struct CloudClientOptions {
    /// the seconds opening the websocket may take
    pub open_timeout: f64,
    /// the seconds an event may take to be answered, reconnections included
    pub response_timeout: f64,
    /// the most seconds between reconnections
    pub max_reconnection_delay: f64,
    /// the most times to reconnect; None for no limit
    pub max_reconnections: Option<i64>,
    /// the proxy settings; none for the environment's, read at each connection
    pub proxies: Option<Proxies>,
}

/// A client of a device's cloud, whose one connection sends one event at a time
pub struct CloudClient {
    uri: String,
    device: String,
    private_key: PrivateKey,
    options: CloudClientOptions,
    // the public key that the keys of jobs are encrypted for, which the link tells the cloud
    job_key: Option<String>,
    // the one connection, if open; its users take turns (`Mutex`, tokio's, as it is held
    // while waiting for the cloud)
    state: Mutex<Option<Socket>>,
}

/// The client's connection, held by the one sending on it
// it holds the client's lock until dropped, so it cannot outlive the client (`'a`)
pub(crate) struct Connection<'a> {
    asked_at: Instant,
    socket: MutexGuard<'a, Option<Socket>>,
    client: &'a CloudClient,
}

/// An open websocket, which a task of its own reads, so that the cloud's pings are answered
/// while nothing is sent
struct Socket {
    frames: mpsc::Sender<String>,
    replies: mpsc::UnboundedReceiver<Vec<u8>>,
}

/// Why a connection could not be used
enum Failure {
    /// worth trying again
    Lost(String),
    TimedOut(String),
}

/// What the websocket's task heard from the cloud
enum Heard {
    Pong,
    Message,
    /// the connection ended
    End,
}

type Websocket = WebSocketStream<MaybeTlsStream<Box<dyn proxy::Stream>>>;

impl Default for CloudClientOptions {
    /// The waits and retries of the settings' defaults
    fn default() -> Self {
        Self {
            open_timeout: 5.0,
            response_timeout: 120.0,
            max_reconnection_delay: 60.0,
            max_reconnections: None,
            proxies: None,
        }
    }
}

impl CloudClient {
    /// A client that sends the device's events to the websocket at `uri`
    pub fn new(
        uri: impl Into<String>,
        device: impl Into<String>,
        private_key: PrivateKey,
        options: CloudClientOptions,
    ) -> Self {
        Self {
            uri: uri.into(),
            device: device.into(),
            private_key,
            options,
            job_key: None,
            state: Mutex::new(None),
        }
    }

    /// The client of the device of these settings, which signs its connection with the key; none if it has no cloud
    pub fn from_settings(settings: &DeviceSettings, private_key: PrivateKey) -> Option<Self> {
        Some(Self::new(
            settings.cloud_events_endpoint()?,
            &settings.default_prefix,
            private_key,
            CloudClientOptions {
                open_timeout: settings.cloud_connection_timeout,
                response_timeout: settings.cloud_response_timeout,
                max_reconnection_delay: settings.cloud_max_reconnection_delay,
                max_reconnections: Some(settings.cloud_connection_max_attempts),
                proxies: None,
            },
        ))
    }

    /// The name of the device whose events this client sends
    pub fn device(&self) -> &str {
        &self.device
    }

    /// The seconds an event may take to be answered, reconnections included
    pub fn response_timeout(&self) -> f64 {
        self.options.response_timeout
    }

    /// Opens a connection to the cloud unless one is open, trying once: the cloud counts the device
    /// online only while it has a connection, which nothing else reopens until the device
    /// has an event to send. Gives whether a connection is open.
    pub async fn ensure_connected(&self) -> bool {
        let mut socket = self.state.lock().await;
        if socket.as_ref().is_some_and(Socket::is_open) {
            return true;
        }
        *socket = self.open_socket().await.ok();
        socket.is_some()
    }

    /// The same client, whose websocket is at another address
    pub fn at(&self, uri: impl Into<String>) -> Self {
        Self::new(
            uri,
            &self.device,
            self.private_key.clone(),
            self.options.clone(),
        )
    }

    /// The same client, whose websockets tell the cloud to encrypt the keys of jobs for the public key
    pub fn with_job_key(self, job_key: Option<String>) -> Self {
        Self { job_key, ..self }
    }

    /// Opens a websocket to use by oneself, signed as those that this client sends events on. Gives it with the
    /// version of the cloud at its other end, if that tells one
    pub async fn connect(
        &self,
    ) -> Result<
        (
            impl Stream<Item = Result<Message, WsError>> + Sink<Message, Error = WsError> + Send + Unpin,
            Option<String>,
        ),
        CloudError,
    > {
        let opened = match self.get_signed_request() {
            Ok(request) => self.open_websocket(request).await,
            Err(failure) => Err(failure),
        };
        opened.map_err(|failure| match failure {
            Failure::Lost(reason) | Failure::TimedOut(reason) => CloudError::Timeout(reason),
        })
    }

    /// Closes the connection to the cloud
    pub async fn close(&self) {
        *self.state.lock().await = None;
    }

    /// Sends the cloud an event already written as JSON, and waits for the cloud's reply to it
    ///
    /// A connection lost before the reply is reopened, after a growing delay, and the
    /// event sent again on it, as the reply to it on the old one is lost with it
    pub async fn send_event_json(
        &self,
        event_id: &str,
        event_json: &str,
        error_prefix: &str,
        max_reconnections: Option<i64>,
    ) -> Result<Value, CloudError> {
        self.take_connection()
            .await
            .send_event_json(event_id, event_json, error_prefix, max_reconnections)
            .await
    }

    /// Takes the connection, for one user at a time
    pub(crate) async fn take_connection(&self) -> Connection<'_> {
        Connection {
            asked_at: Instant::now(),
            socket: self.state.lock().await,
            client: self,
        }
    }

    /// Opens a websocket to the cloud, and starts the task that runs it
    async fn open_socket(&self) -> Result<Socket, Failure> {
        let request = self.get_signed_request()?;
        let (websocket, _) = self.open_websocket(request).await?;
        let (frames, frames_receiver) = mpsc::channel(1);
        let (replies_sender, replies) = mpsc::unbounded_channel();
        tokio::spawn(run_socket(websocket, frames_receiver, replies_sender));
        Ok(Socket { frames, replies })
    }

    /// The request that opens the websocket, signed so that the cloud knows which device it is
    fn get_signed_request(&self) -> Result<Request, Failure> {
        let request_id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp_micros() as f64 / 1e6;
        let timestamp = float_repr(now);
        let message = format!("{}-{request_id}-{timestamp}", self.device);
        let signature = self.private_key.sign(message.as_bytes()).map_err(lose)?;
        let mut request = self.uri.as_str().into_client_request().map_err(lose)?;
        for (name, value) in [
            ("x-request-id", &request_id),
            ("x-timestamp", &timestamp),
            ("x-signature", &signature),
            ("x-id", &self.device),
        ] {
            let value = HeaderValue::from_bytes(value.as_bytes()).map_err(lose)?;
            request.headers_mut().insert(name, value);
        }
        if let Some(key) = &self.job_key {
            let message = format!("{message}-{key}");
            let signature = self.private_key.sign(message.as_bytes()).map_err(lose)?;
            for (name, value) in [
                (JOB_KEY_HEADER, key),
                (JOB_KEY_SIGNATURE_HEADER, &signature),
            ] {
                let value = HeaderValue::from_bytes(value.as_bytes()).map_err(lose)?;
                request.headers_mut().insert(name, value);
            }
        }
        let version = HeaderValue::from_static(env!("CARGO_PKG_VERSION"));
        request.headers_mut().insert(VERSION_HEADER, version);
        Ok(request)
    }

    /// Connects, through a proxy if the environment gives one, and upgrades to a websocket,
    /// within the time opening may take. Gives it with the version that the other end tells
    async fn open_websocket(
        &self,
        request: Request,
    ) -> Result<(Websocket, Option<String>), Failure> {
        let (host, port, is_secure) = self.read_address(request.uri())?;
        let proxies = match &self.options.proxies {
            Some(proxies) => proxies.clone(),
            None => Proxies::from_environment(),
        };
        let handshake = async {
            let stream = proxy::open_stream(&proxies, &host, port, is_secure)
                .await
                .map_err(Failure::Lost)?;
            client_async_tls(request, stream).await.map_err(lose)
        };
        let (websocket, response) = timeout(to_duration(self.options.open_timeout), handshake)
            .await
            .map_err(|_| {
                Failure::TimedOut("timed out while waiting for handshake response".to_owned())
            })??;
        let version = response.headers().get(VERSION_HEADER);
        let version = version.and_then(|version| version.to_str().ok());
        Ok((websocket, version.map(str::to_owned)))
    }

    /// The host and port of a `ws` or `wss` address, and whether it is the latter
    fn read_address(&self, uri: &Uri) -> Result<(String, u16, bool), Failure> {
        let (Some(host), Some(scheme @ ("ws" | "wss"))) = (uri.host(), uri.scheme_str()) else {
            return Err(Failure::Lost(format!("{} isn't a valid URI", self.uri)));
        };
        let is_secure = scheme == "wss";
        let port = uri.port_u16().unwrap_or(if is_secure { 443 } else { 80 });
        Ok((host.to_owned(), port, is_secure))
    }
}

impl Connection<'_> {
    /// Sends the event as [`CloudClient::send_event_json`] does, keeping the connection
    pub(crate) async fn send_event_json(
        &mut self,
        event_id: &str,
        event_json: &str,
        error_prefix: &str,
        max_reconnections: Option<i64>,
    ) -> Result<Value, CloudError> {
        let deadline = self.start_deadline();
        let reply = self
            .send_until_answered(event_id, event_json, deadline, max_reconnections)
            .await
            .map_err(|error| CloudError::Timeout(format!("{error_prefix}{error}")))?;
        check_success(reply, error_prefix)
    }

    /// When the event being sent must be answered by
    fn start_deadline(&mut self) -> Instant {
        // counted from when the connection was asked for, so that what waits for others to
        // be sent does not wait on top of them
        let deadline = self.asked_at + to_duration(self.client.options.response_timeout);
        self.asked_at = Instant::now();
        deadline
    }

    /// Sends the event, and again on a new connection while the connection is lost
    async fn send_until_answered(
        &mut self,
        event_id: &str,
        event_json: &str,
        deadline: Instant,
        max_reconnections: Option<i64>,
    ) -> Result<Value, String> {
        let options = &self.client.options;
        let max_delay = options.max_reconnection_delay;
        let mut delay = max_delay.min(FIRST_RECONNECTION_DELAY);
        let max_attempts = count_max_attempts(max_reconnections.or(options.max_reconnections));
        let mut attempts = 0;
        loop {
            self.check_deadline(deadline)?;
            check_attempts_left(attempts, max_attempts)?;
            if self.socket.is_none() {
                attempts += 1;
            }
            match self.send_once(event_id, event_json, deadline).await {
                Ok(reply) => return Ok(reply),
                Err(Failure::TimedOut(error)) => return Err(error),
                Err(Failure::Lost(error)) => {
                    *self.socket = None;
                    check_attempts_left(attempts, max_attempts)?;
                    tracing::warn!("Connection lost ({error}). Reconnecting in {delay} seconds...");
                    // They are new every morning. Great is your faithfulness. (Lamentations 3:23)
                    tokio::time::sleep(to_duration(delay)).await;
                    delay = (delay * 2.0).min(max_delay);
                }
            }
        }
    }

    /// Gives up once the event's time to be answered is over
    fn check_deadline(&self, deadline: Instant) -> Result<(), String> {
        if Instant::now() > deadline {
            return Err(format!(
                "response took longer than timeout {}s",
                float_repr(self.client.options.response_timeout)
            ));
        }
        Ok(())
    }

    /// Sends the event on the connection, opening it if there is none, and waits for the
    /// reply
    async fn send_once(
        &mut self,
        event_id: &str,
        event_json: &str,
        deadline: Instant,
    ) -> Result<Value, Failure> {
        // `empty.insert` puts the new socket in the client and lends it back
        let socket = match &mut *self.socket {
            Some(socket) => socket,
            empty => empty.insert(self.client.open_socket().await?),
        };
        let time_left = deadline.saturating_duration_since(Instant::now());
        if !socket.is_open() {
            return Err(lose_closed());
        }
        let reply = timeout(time_left, socket.request_reply(event_id, event_json)).await;
        reply.map_err(|_| {
            Failure::TimedOut(format!("timed out in {:.1}s", time_left.as_secs_f64()))
        })?
    }
}

impl Socket {
    /// Whether frames can still be sent and replies received
    fn is_open(&self) -> bool {
        !self.frames.is_closed() && !self.replies.is_closed()
    }

    /// Sends the event and waits for the reply that has its id, skipping the other messages
    async fn request_reply(&mut self, event_id: &str, event_json: &str) -> Result<Value, Failure> {
        self.frames
            .send(event_json.to_owned())
            .await
            .map_err(|_| lose_closed())?;
        loop {
            let bytes = self.replies.recv().await.ok_or_else(lose_closed)?;
            if let Ok(reply) = serde_json::from_slice::<Value>(&bytes)
                && reply.get("id").and_then(Value::as_str) == Some(event_id)
            {
                return Ok(reply);
            }
        }
    }
}

/// The seconds as a duration, none for a negative number
fn to_duration(seconds: f64) -> Duration {
    Duration::try_from_secs_f64(seconds.max(0.0)).unwrap_or(Duration::from_secs(u32::MAX.into()))
}

/// The reply, if the cloud says in it that it took the event
fn check_success(reply: Value, error_prefix: &str) -> Result<Value, CloudError> {
    if reply.get("status").and_then(Value::as_str) == Some("success") {
        return Ok(reply);
    }
    let detail = match reply.get("detail") {
        None | Some(Value::Null) => "None".to_owned(),
        Some(Value::String(detail)) => detail.clone(),
        Some(other) => other.to_string(),
    };
    Err(CloudError::Rejected(format!("{error_prefix}{detail}")))
}

/// The most connections to try: the first, and each reconnection; none for no limit
fn count_max_attempts(max_reconnections: Option<i64>) -> Option<i64> {
    max_reconnections.map(|most| most.saturating_add(1))
}

/// Gives up once the most connections have been tried
fn check_attempts_left(attempts: i64, max_attempts: Option<i64>) -> Result<(), String> {
    match max_attempts {
        Some(most) if attempts >= most => {
            Err(format!("maximum connection attempts {most} exceeded"))
        }
        _ => Ok(()),
    }
}

/// The failure of a connection lost to `error`
fn lose(error: impl Display) -> Failure {
    Failure::Lost(error.to_string())
}

/// The failure of a connection that closed
fn lose_closed() -> Failure {
    lose("the connection closed")
}

/// Sends the websocket the frames to send, passes on the cloud's messages and pings it, until the
/// connection ends
async fn run_socket(
    websocket: Websocket,
    mut frames: mpsc::Receiver<String>,
    replies: mpsc::UnboundedSender<Vec<u8>>,
) {
    let (mut sink, mut stream) = websocket.split();
    let mut pings = tokio::time::interval_at(Instant::now() + PING_INTERVAL, PING_INTERVAL);
    pings.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut is_awaiting_pong = false;
    loop {
        // `select!` waits for whichever of the three happens first
        tokio::select! {
            frame = frames.recv() => {
                let Some(frame) = frame else {
                    let _ = sink.close().await;
                    return;
                };
                if sink.send(Message::text(frame)).await.is_err() {
                    return;
                }
            }
            message = stream.next() => match receive_message(message, &mut sink, &replies).await {
                Heard::Pong => is_awaiting_pong = false,
                Heard::Message => {}
                Heard::End => return,
            },
            _ = pings.tick() => {
                if is_awaiting_pong || sink.send(Message::Ping(Default::default())).await.is_err() {
                    return;
                }
                is_awaiting_pong = true;
            }
        }
    }
}

/// Passes on a message of the cloud's, and says what it was
async fn receive_message(
    message: Option<Result<Message, WsError>>,
    sink: &mut SplitSink<Websocket, Message>,
    replies: &mpsc::UnboundedSender<Vec<u8>>,
) -> Heard {
    match message {
        Some(Ok(message @ (Message::Text(_) | Message::Binary(_)))) => {
            let _ = replies.send(message.into_data().to_vec());
            Heard::Message
        }
        Some(Ok(Message::Pong(_))) => Heard::Pong,
        Some(Ok(Message::Close(_))) => {
            // answers the close, then ends
            let _ = sink.flush().await;
            Heard::End
        }
        Some(Ok(_)) => {
            let _ = sink.flush().await;
            Heard::Message
        }
        Some(Err(_)) | None => Heard::End,
    }
}
