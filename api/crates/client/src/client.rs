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
//! The connection of a program to a cloud.

use std::fmt;
use std::io::{self, Read};
use std::path::Path;
use std::time::Duration;

use serde_json::{Map, Value};
use tempfile::NamedTempFile;
use ureq::http::{Request, Response};
use ureq::{Agent, Body, Proxy};
use url::{Host, Url};

use crate::error::{ClientError, ErrorKind};
use crate::operations::{Gives, Operation, get_operations};

const API_PATH: [&str; 2] = ["api", "v1"];
const CONNECT_TIME: Duration = Duration::from_secs(10);
/// How long the cloud may think, which may have to ask a device first.
const ANSWER_TIME: Duration = Duration::from_secs(120);
/// How long an answer may take from its first byte to its last. A large file on a slow line has to fit.
const READ_TIME: Duration = Duration::from_secs(60 * 60);
/// The longest value that is read, in bytes. The result of a job has every shot.
const MAX_VALUE: u64 = 512 * 1024 * 1024;

/// A program's way to a cloud, with the token of one user. Several threads may use one.
pub struct Client {
    agent: Agent,
    url: Url,
    token: Option<String>,
}

impl Client {
    /// Makes ready to ask the cloud at an address, such as `https://cloud.example.com`. Nothing is asked yet. Without a token
    /// it can be asked little.
    ///
    /// # Errors
    ///
    /// Fails if the address is none, or is without `https` and not on this machine, as anyone on the way could read the token.
    pub fn connect(url: &str, token: Option<&str>) -> Result<Self, ClientError> {
        let url = read_url(url)?;
        // Without https a proxy could read the token, and what is on this machine needs none.
        let proxy = (url.scheme() == "https")
            .then(Proxy::try_from_env)
            .flatten();
        let config = Agent::config_builder()
            .proxy(proxy)
            .http_status_as_error(false)
            // It would send the token elsewhere, or ask for something else than was meant.
            .max_redirects(0)
            .timeout_connect(Some(CONNECT_TIME))
            .timeout_recv_response(Some(ANSWER_TIME))
            .timeout_recv_body(Some(READ_TIME))
            .user_agent(concat!("qrace-cloud-client/", env!("CARGO_PKG_VERSION")))
            .build();
        Ok(Self {
            agent: config.into(),
            url,
            token: token.map(str::to_owned),
        })
    }

    /// Asks for an operation by its name, with its arguments as an object, and gives what the cloud answers: `null` if it only
    /// says that it is done.
    ///
    /// # Errors
    ///
    /// Fails if there is no such operation, if it takes other arguments, or if the cloud does not do it.
    pub fn call(&self, operation: &str, arguments: &Value) -> Result<Value, ClientError> {
        let text = self.call_json(operation, arguments)?;
        serde_json::from_str(&text)
            .map_err(|error| unreadable(&format!("the answer is no JSON: {error}")))
    }

    /// Asks as [`call`](Self::call) does, and gives the answer as the text of JSON.
    ///
    /// # Errors
    ///
    /// Fails as [`call`](Self::call) does.
    pub fn call_json(&self, operation: &str, arguments: &Value) -> Result<String, ClientError> {
        let operation = find_operation(operation)?;
        if operation.gives == Gives::File {
            let name = &operation.name;
            return Err(invalid(format!("{name} gives a file: download it")));
        }
        let mut answer = self.ask(operation, arguments)?;
        let is_json = answer.body().mime_type() == Some("application/json");
        let text = read_text(&mut answer)?;
        Ok(match text {
            text if text.is_empty() => "null".to_owned(),
            text if is_json => text,
            text => Value::from(text).to_string(),
        })
    }

    /// Asks for an operation as [`call`](Self::call) does, and writes what the cloud gives into a file: all that a job
    /// measured, for one.
    ///
    /// # Errors
    ///
    /// Fails as [`call`](Self::call) does, or if the file cannot be written, which is then as it was before.
    pub fn download(
        &self,
        operation: &str,
        arguments: &Value,
        file: &Path,
    ) -> Result<(), ClientError> {
        let operation = find_operation(operation)?;
        if operation.gives == Gives::Nothing {
            let name = &operation.name;
            return Err(invalid(format!("{name} gives nothing to write")));
        }
        let mut answer = self.ask(operation, arguments)?;
        write_file(answer.body_mut().as_reader(), file).map_err(|error| {
            let message = format!("{} cannot be written: {error}", file.display());
            ClientError::new(ErrorKind::Io, message)
        })
    }

    /// Sends the request of an operation, and gives the answer if it is a good one.
    fn ask(&self, operation: &Operation, arguments: &Value) -> Result<Response<Body>, ClientError> {
        let arguments = check_arguments(operation, arguments)?;
        let mut request = Request::builder()
            .method(operation.method.as_str())
            .uri(self.write_url(operation, &arguments)?.as_str());
        if let Some(token) = &self.token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let to_error = |error| invalid(format!("the token cannot be sent: {error}"));
        let answered = if operation.has_body {
            let body = write_body(operation, &arguments);
            let request = request.header("content-type", "application/json");
            self.agent.run(request.body(body).map_err(to_error)?)
        } else {
            self.agent.run(request.body(()).map_err(to_error)?)
        };
        let mut answer = answered.map_err(|error| {
            let message = format!("{} cannot be reached: {error}", self.url);
            ClientError::new(ErrorKind::Unavailable, message)
        })?;
        match answer.status().as_u16() {
            200..300 => Ok(answer),
            status => Err(ClientError::from_answer(status, &read_text(&mut answer)?)),
        }
    }

    /// The address of an operation with its arguments.
    fn write_url(
        &self,
        operation: &Operation,
        arguments: &Map<String, Value>,
    ) -> Result<Url, ClientError> {
        let mut url = self.url.clone();
        let mut segments = url.path_segments_mut().expect("it has a host");
        for part in operation.path.split('/').skip(1) {
            let name = part
                .strip_prefix('{')
                .and_then(|part| part.strip_suffix('}'));
            let Some(name) = name else {
                segments.push(part);
                continue;
            };
            let value = arguments.get(name).map(|value| write_text(name, value));
            let operation = &operation.name;
            match value.transpose()?.as_deref() {
                None | Some("" | "." | "..") => {
                    return Err(invalid(format!("{operation} needs a {name}")));
                }
                // An address leaves some of them out, and would then be that of something else.
                Some(value) if value.contains(char::is_control) => {
                    let message = format!("{operation} takes no {name} with a control character");
                    return Err(invalid(message));
                }
                Some(value) => segments.push(value),
            };
        }
        drop(segments);
        for name in &operation.query {
            if let Some(value) = arguments.get(name).filter(|value| !value.is_null()) {
                url.query_pairs_mut()
                    .append_pair(name, &write_text(name, value)?);
            }
        }
        Ok(url)
    }
}

impl fmt::Debug for Client {
    /// Shows the address, and never the token.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Client")
            .field("url", &self.url.as_str())
            .finish_non_exhaustive()
    }
}

/// Reads the address of a cloud, and gives that of its API.
fn read_url(text: &str) -> Result<Url, ClientError> {
    let mut url =
        Url::parse(text).map_err(|error| invalid(format!("{text} is no address: {error}")))?;
    let is_own_machine = match url.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    };
    if url.scheme() != "https" && !(url.scheme() == "http" && is_own_machine) {
        let message = format!("{text} is without https: anyone on the way could read the token");
        return Err(invalid(message));
    }
    url.set_query(None);
    url.set_fragment(None);
    url.path_segments_mut()
        .expect("it has a host")
        .pop_if_empty()
        .extend(API_PATH);
    Ok(url)
}

/// Finds an operation by its name.
fn find_operation(name: &str) -> Result<&'static Operation, ClientError> {
    get_operations()
        .get(name)
        .ok_or_else(|| invalid(format!("a cloud has no operation {name:?}")))
}

/// Refuses arguments that an operation does not take, as a misspelt one would otherwise go unseen.
fn check_arguments(
    operation: &Operation,
    arguments: &Value,
) -> Result<Map<String, Value>, ClientError> {
    let name = &operation.name;
    let arguments = match arguments {
        Value::Null => Map::new(),
        Value::Object(arguments) => arguments.clone(),
        _ => return Err(invalid(format!("the arguments of {name} are no object"))),
    };
    for argument in arguments.keys() {
        if !operation.takes.contains(argument) {
            let takes = match operation.takes.as_slice() {
                [] => "nothing".to_owned(),
                takes => takes.join(", "),
            };
            let message = format!("{name} takes no {argument:?}: it takes {takes}");
            return Err(invalid(message));
        }
    }
    Ok(arguments)
}

/// The body of a request: the arguments that are neither in its path nor in its query.
fn write_body(operation: &Operation, arguments: &Map<String, Value>) -> String {
    let is_elsewhere = |name: &str| {
        operation.query.iter().any(|other| other == name)
            || operation.path.contains(&format!("{{{name}}}"))
    };
    let body: Map<String, Value> = arguments
        .iter()
        .filter(|(name, _)| !is_elsewhere(name))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    Value::from(body).to_string()
}

/// The text of an argument that is part of an address.
fn write_text(name: &str, value: &Value) -> Result<String, ClientError> {
    match value {
        Value::String(text) => Ok(text.clone()),
        Value::Bool(_) | Value::Number(_) => Ok(value.to_string()),
        _ => Err(invalid(format!(
            "{name} is one text, number, true or false"
        ))),
    }
}

/// Reads an answer to its end.
fn read_text(answer: &mut Response<Body>) -> Result<String, ClientError> {
    let body = answer.body_mut().with_config().limit(MAX_VALUE);
    body.read_to_string()
        .map_err(|error| unreadable(&format!("the answer broke off: {error}")))
}

/// Writes all there is to read into a file, which gets its name once it is whole.
fn write_file(mut content: impl Read, file: &Path) -> io::Result<()> {
    let folder = match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // As for any new file. Its own would let nobody else read it.
        builder.permissions(std::fs::Permissions::from_mode(0o666));
    }
    let mut part: NamedTempFile = builder.prefix(".qrace-").tempfile_in(folder)?;
    io::copy(&mut content, &mut part)?;
    part.as_file().sync_all()?;
    part.persist(file)?;
    Ok(())
}

/// The error of something that was asked in a way that makes no sense.
fn invalid(message: String) -> ClientError {
    ClientError::new(ErrorKind::InvalidInput, message)
}

/// The error of an answer that cannot be read.
fn unreadable(message: &str) -> ClientError {
    ClientError::new(ErrorKind::Unavailable, message)
}
