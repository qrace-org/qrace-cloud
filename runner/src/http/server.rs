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

//! The API of the devices, and the server that serves it

use std::net::{IpAddr, SocketAddr};
use std::num::NonZero;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, Request as HttpRequest, State};
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use indexmap::IndexMap;
use tokio::net::TcpListener;
use tokio::task::JoinSet;

use crate::http::checks::Checks;
use crate::http::device::{Device, StartError};
use crate::http::link::Link;
use crate::http::middleware::cors::Cors;
use crate::http::openapi::Openapi;
use crate::http::reply::{ApiError, Reply};
use crate::http::request::{Request, percent_decode};
use crate::http::router::{self, Call, Matched};
use crate::libs::circuits::CircuitPool;
use crate::libs::config;
use crate::libs::config::Devices;
use crate::libs::crypto::KeyPair;

/// The target of the lines that log each request served
pub const ACCESS_LOG: &str = "uvicorn.access";

/// The target of the lines that log what each registered client asked for
pub const CLIENTS_LOG: &str = "qrace-runner.clients";

/// The target of the lines that log whether each device is linked to its cloud
pub const LINK_LOG: &str = "qrace-runner.link";

/// Why the API could not be served
#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error(transparent)]
    Start(#[from] StartError),
    #[error("cannot serve on {0}: {1}")]
    Io(String, std::io::Error),
}

/// How the API is served
#[derive(Debug, Clone)]
pub struct ServeOptions {
    pub host: String,
    /// the port; none for the first device's
    pub port: Option<i64>,
    /// the proxies whose `x-forwarded-proto` is believed, separated by commas, or `*`
    pub forwarded_allow_ips: Option<String>,
    /// what opens the keys of jobs of encrypted projects
    pub job_keys: Option<KeyPair>,
}

/// The API of the devices, the first of which is the default
pub struct Api {
    devices: IndexMap<String, Device>,
    cors: Option<Cors>,
    forwarded_allow_ips: String,
    pub(crate) openapi: Openapi,
    /// the threads that read the circuits of uploads, one for each processor
    pub(crate) circuits: CircuitPool,
    pub(crate) checks: Checks,
}

impl Api {
    /// Starts each of the devices
    pub async fn start(devices: &Devices) -> Result<Self, StartError> {
        let cors = get_cors(devices);
        let mut started = IndexMap::new();
        for settings in devices.iter() {
            let name = settings.default_prefix.clone();
            started.insert(name, Device::start(settings.clone()).await?);
        }
        let processors = std::thread::available_parallelism().map_or(1, NonZero::get);
        let forwarded_allow_ips =
            std::env::var("FORWARDED_ALLOW_IPS").unwrap_or_else(|_| "127.0.0.1".to_owned());
        Ok(Self {
            devices: started,
            cors,
            forwarded_allow_ips,
            openapi: Openapi::read(),
            circuits: CircuitPool::new(processors).map_err(refuse_threads)?,
            checks: Checks::start().map_err(refuse_threads)?,
        })
    }

    /// The API, which also takes jobs of encrypted projects, whose keys are encrypted for the pair
    pub fn with_job_keys(mut self, pair: &KeyPair) -> Self {
        for device in self.devices.values_mut() {
            device.job_keys = Some(pair.clone());
        }
        self
    }

    /// The routes of the API, as a service of every path
    pub fn router(self) -> Router {
        // an `Arc`, as every request being served reads the same `Api`
        Router::new()
            .fallback(serve_request)
            .with_state(Arc::new(self))
    }

    /// The links of the devices that a cloud shares
    pub fn links(&self) -> Vec<Link> {
        let links = self.devices.values().filter_map(|device| {
            let client = device.cloud_client()?;
            let endpoint = device.settings.cloud_link_endpoint()?;
            let max_delay = device.settings.cloud_max_reconnection_delay.max(0.0);
            let public_key = device.public_key().map(str::to_owned);
            Some(Link::new(
                client.at(endpoint).with_job_key(public_key),
                Duration::from_secs_f64(max_delay),
            ))
        });
        links.collect()
    }

    /// The devices served
    pub(crate) fn devices(&self) -> impl Iterator<Item = &Device> {
        self.devices.values()
    }

    /// Answers a request, with what the Python backend's middleware adds
    async fn answer(&self, request: Request) -> Response {
        let preflight = self.cors.as_ref().and_then(|cors| cors.preflight(&request));
        let outcome = match preflight {
            Some(reply) => Ok(reply),
            None => self.dispatch(&request).await,
        };
        // an internal error is one that no middleware of the Python backend's handles, so
        // its reply gets neither the CORS headers nor a request id
        let reply = match outcome {
            Err(error @ ApiError::Internal(_)) => return error.into_reply().into_response(),
            Ok(reply) if is_preflight_request(&request) => reply,
            Ok(reply) => self.add_cors_headers(&request, reply),
            Err(error) => self.add_cors_headers(&request, error.into_reply()),
        };
        let id = request
            .header("x-qrace-request-id")
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let reply = reply.header("x-request-id", id);
        reply.into_response()
    }

    /// Answers the request by the route of its path and method
    async fn dispatch(&self, request: &Request) -> Result<Reply, ApiError> {
        let (device, prefix, rest) = self
            .find_device(&request.path)
            .ok_or_else(|| ApiError::Internal("no device is served".to_owned()))?;
        match router::find(&request.method, rest) {
            Matched::Route(route, parameters) => {
                let call = Call {
                    api: self,
                    device,
                    prefix: &prefix,
                    parameters,
                    request,
                };
                (route.handle)(&call).await
            }
            Matched::WrongMethod(allowed) => {
                let body = "{\"detail\":\"Method Not Allowed\"}".to_owned();
                Ok(Reply::json(StatusCode::METHOD_NOT_ALLOWED, body).header("allow", allowed))
            }
            Matched::None => self.answer_unknown_path(request, &prefix, rest),
        }
    }

    /// The device the path names, the prefix that named it and the rest of the path
    // the rest returned is a part of `path` itself, not a copy: the lifetime `'p` says so
    fn find_device<'p>(&self, path: &'p str) -> Option<(&Device, String, &'p str)> {
        let segment = path
            .strip_prefix('/')
            .and_then(|path| path.split('/').next())
            .unwrap_or_default();
        match self.devices.get(segment) {
            Some(device) => {
                let prefix = format!("/{segment}");
                let rest = &path[prefix.len()..];
                Some((device, prefix, rest))
            }
            None => Some((self.devices.first()?.1, String::new(), path)),
        }
    }

    /// The answer to a path no route has: a redirect to the path with its trailing slash
    /// added or removed, if a route has that
    fn answer_unknown_path(
        &self,
        request: &Request,
        prefix: &str,
        rest: &str,
    ) -> Result<Reply, ApiError> {
        if let Some(path) = find_slash_redirect(&request.path, prefix, rest) {
            let host = request.header("host").unwrap_or_default();
            let mut url = format!("{}://{host}{path}", self.get_scheme(request));
            if !request.query.is_empty() {
                url = format!("{url}?{}", request.query);
            }
            return Ok(Reply::empty(StatusCode::TEMPORARY_REDIRECT)
                .header("content-length", "0")
                .header("location", quote_url(&url)));
        }
        Err(ApiError::Status(
            StatusCode::NOT_FOUND,
            "Not Found".to_owned(),
        ))
    }

    /// The scheme the client used, as a proxy that is trusted says
    fn get_scheme(&self, request: &Request) -> &'static str {
        let is_trusted = self.forwarded_allow_ips.split(',').any(|trusted| {
            let trusted = trusted.trim();
            trusted == "*"
                || request
                    .address
                    .is_some_and(|address| trusted.parse() == Ok(address))
        });
        let forwarded = if is_trusted {
            request.header("x-forwarded-proto")
        } else {
            None
        };
        match forwarded.as_deref().map(str::trim) {
            Some("https" | "wss") => "https",
            _ => "http",
        }
    }

    /// The reply with the CORS headers the request gets, if any origin is allowed at all
    fn add_cors_headers(&self, request: &Request, reply: Reply) -> Reply {
        match &self.cors {
            Some(cors) => cors.apply(request, reply),
            None => reply,
        }
    }
}

/// Starts the devices and serves their API until the process is told to stop
pub async fn serve(devices: &Devices, options: &ServeOptions) -> Result<(), ServeError> {
    let mut api = Api::start(devices).await?;
    if let Some(pair) = &options.job_keys {
        api = api.with_job_keys(pair);
    }
    if let Some(trusted) = &options.forwarded_allow_ips {
        api.forwarded_allow_ips.clone_from(trusted);
    }
    let port = options.port.unwrap_or(devices.default_device().port);
    let address = format!("{}:{port}", options.host);
    let failed = |error| ServeError::Io(address.clone(), error);
    let listener = listen(&options.host, port).await.map_err(failed)?;
    tracing::info!("starting app at {}", config::datetime::utc_now_str());
    tracing::info!("serving on http://{address}");
    let links = api.links();
    let router = api.router();
    // dropped with this set when serving ends
    let mut open_links = JoinSet::new();
    for link in links {
        open_links.spawn(link.keep_open(router.clone()));
    }
    let service = router.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
        .with_graceful_shutdown(wait_for_stop_signal())
        .await
        .map_err(failed)
}

/// The CORS answers, over the origins of every device
fn get_cors(devices: &Devices) -> Option<Cors> {
    let mut origins = Vec::new();
    for settings in devices.iter() {
        origins.extend(settings.cors_origins.clone());
    }
    Cors::new(origins)
}

/// The error of threads for circuits that do not start
fn refuse_threads(error: std::io::Error) -> StartError {
    StartError::Io("circuit threads".to_owned(), error)
}

/// Answers every request the server gets, and logs it
async fn serve_request(State(api): State<Arc<Api>>, request: HttpRequest) -> Response {
    let client = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0);
    let (parts, body) = request.into_parts();
    let line = format!("{} {} {:?}", parts.method, parts.uri, parts.version);
    let response = answer_in_task(api, parts, body, client).await;
    log_served(client, &line, response.status());
    response
}

/// Reads the request's body and answers it, in a task of its own, so that a client that goes
/// away does not leave a request half done, and one that panics is answered
async fn answer_in_task(
    api: Arc<Api>,
    parts: Parts,
    body: Body,
    client: Option<SocketAddr>,
) -> Response {
    let task = tokio::spawn(async move {
        // the client gave up on the body, so nothing is to be done
        let body = axum::body::to_bytes(body, usize::MAX).await.ok()?;
        let address = client.map(|client| client.ip());
        Some(api.answer(get_request(parts, body, address)).await)
    });
    match task.await {
        Ok(Some(response)) => response,
        Ok(None) => Reply::empty(StatusCode::BAD_REQUEST).into_response(),
        Err(error) => ApiError::Internal(error.to_string())
            .into_reply()
            .into_response(),
    }
}

/// The request as the routes read it
fn get_request(parts: Parts, body: Bytes, address: Option<IpAddr>) -> Request {
    Request {
        method: parts.method,
        path: percent_decode(parts.uri.path()),
        query: parts.uri.query().unwrap_or_default().to_owned(),
        headers: parts.headers,
        body,
        address,
    }
}

/// Logs a request served as uvicorn logs it, whatever the log level
fn log_served(client: Option<SocketAddr>, line: &str, status: StatusCode) {
    let client = match client {
        Some(client) => client.to_string(),
        None => "-".to_owned(),
    };
    tracing::info!(
        target: ACCESS_LOG,
        "{client} - \"{line}\" {} {}",
        status.as_u16(),
        status.canonical_reason().unwrap_or_default()
    );
}

/// Whether the browser only asks if it may send a request
fn is_preflight_request(request: &Request) -> bool {
    request.method == Method::OPTIONS
        && request.header("access-control-request-method").is_some()
        && request.header("origin").is_some()
}

/// The path with its trailing slash added or removed, if a route has that
fn find_slash_redirect(path: &str, prefix: &str, rest: &str) -> Option<String> {
    if rest == "/" {
        return None;
    }
    let path = if rest.ends_with('/') {
        path.trim_end_matches('/').to_owned()
    } else {
        format!("{path}/")
    };
    let other = path.strip_prefix(prefix).unwrap_or(&path);
    router::has_path(other).then_some(path)
}

/// The URL with what a URL may not hold escaped
fn quote_url(url: &str) -> String {
    const SAFE: &[u8] = b"_.-~:/%#?=@[]!$&'()*+,;";
    url.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || SAFE.contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// A socket listening on the host and port
async fn listen(host: &str, port: i64) -> std::io::Result<TcpListener> {
    let port =
        u16::try_from(port).map_err(|_| std::io::Error::other("the port is out of range"))?;
    TcpListener::bind((host, port)).await
}

/// Resolves when the process is told to stop
async fn wait_for_stop_signal() {
    use tokio::signal::unix::{SignalKind, signal};

    let terminate = signal(SignalKind::terminate());
    let interrupted = tokio::signal::ctrl_c();
    match terminate {
        Ok(mut terminate) => {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupted => {}
            }
        }
        Err(_) => {
            let _ = interrupted.await;
        }
    }
}
