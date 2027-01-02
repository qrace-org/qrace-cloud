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

//! The answers a request gets, and the errors that become them, as the Python backend's
//! framework gives them

pub(crate) mod file;

use axum::body::Body;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::response::Response;
use serde::Serialize;

use crate::libs::circuits::UploadError;
use crate::libs::cloud::CloudError;
use crate::libs::config::pyjson::{to_model_json, to_response};
use crate::libs::db::DbError;
use crate::libs::validation::json::Json;
use crate::libs::validation::values::Detail;
use crate::services::bookings::BookingError;
use crate::services::devices::DevicesError;
use crate::services::jobs::JobError;

/// A response before it is one of the server's
pub(crate) struct Reply {
    pub status: StatusCode,
    pub headers: Vec<(HeaderName, String)>,
    pub body: Body,
}

impl Reply {
    /// A response whose one header is `content-type`, to chain the others to
    pub fn new(status: StatusCode, content_type: &str, body: impl Into<Body>) -> Self {
        Self {
            status,
            headers: vec![(
                HeaderName::from_static("content-type"),
                content_type.to_owned(),
            )],
            body: body.into(),
        }
    }

    /// A response with no body and no header
    pub fn empty(status: StatusCode) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Body::empty(),
        }
    }

    /// A `text/plain` response in UTF-8, as Starlette's `PlainTextResponse` is
    pub fn text(status: StatusCode, text: impl Into<String>) -> Self {
        Self::new(status, "text/plain; charset=utf-8", text.into())
    }

    /// A response of JSON already written
    pub fn json(status: StatusCode, json: String) -> Self {
        Self::new(status, "application/json", json)
    }

    /// The reply with one more header, sent beside any it has of the same name
    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers
            .push((HeaderName::from_static(name), value.into()));
        self
    }

    /// What the server sends: each header's characters as the Latin-1 bytes Starlette writes
    pub fn into_response(self) -> Response {
        let mut response = Response::new(self.body);
        *response.status_mut() = self.status;
        for (name, value) in self.headers {
            let bytes: Vec<u8> = value.chars().map(|c| c as u8).collect();
            if let Ok(value) = HeaderValue::from_bytes(&bytes) {
                response.headers_mut().append(name, value);
            }
        }
        response
    }
}

/// A 200 of the value, written as FastAPI writes the value of a route that declares its
/// type
pub(crate) fn model<T: Serialize + ?Sized>(value: &T) -> Result<Reply, ApiError> {
    Ok(Reply::json(StatusCode::OK, to_model_json(value)?))
}

/// A 200 of the value, written as FastAPI writes the value of a route that declares no
/// type
pub(crate) fn plain<T: Serialize + ?Sized>(value: &T) -> Result<Reply, ApiError> {
    Ok(Reply::json(StatusCode::OK, to_response(value)?))
}

/// The answer of a route that only says it did what was asked
#[derive(serde::Serialize)]
pub(crate) struct Success {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

/// A 200 that only says the request was done
pub(crate) fn success(detail: impl Into<Option<String>>) -> Result<Reply, ApiError> {
    model(&Success {
        status: "success",
        detail: detail.into(),
    })
}

/// What a route answers instead of its value
#[derive(Debug)]
pub(crate) enum ApiError {
    /// the status, with the message as the body's detail
    Status(StatusCode, String),
    /// the same, whose message may quote circuits and is not logged
    Quoting(StatusCode, String),
    Validation(Vec<Detail>),
    Circuit {
        message: String,
        circuit_index: usize,
        line: Option<u32>,
        column: Option<u32>,
    },
    /// a server error the Python backend expects, whose message it keeps to itself
    Unexpected(String),
    /// one it does not expect, which it answers without its middleware
    Internal(String),
}

/// Declares a function for each status, which gives its error of a message
macro_rules! status_error {
    ($($name:ident => $status:ident),*) => {
        $(pub(crate) fn $name(message: impl Into<String>) -> ApiError {
            ApiError::Status(StatusCode::$status, message.into())
        })*
    };
}

status_error!(
    bad_request => BAD_REQUEST,
    unauthorized => UNAUTHORIZED,
    forbidden => FORBIDDEN,
    not_found => NOT_FOUND,
    conflict => CONFLICT,
    precondition_failed => PRECONDITION_FAILED,
    unprocessable => UNPROCESSABLE_ENTITY,
    too_many_requests => TOO_MANY_REQUESTS
);

/// The body of an error
#[derive(Serialize)]
struct Failure<T> {
    detail: T,
}

/// What is wrong with a circuit of an upload, and where
#[derive(Serialize)]
struct CircuitDetail<'a> {
    message: &'a str,
    circuit_index: usize,
    line: Option<u32>,
    column: Option<u32>,
}

impl ApiError {
    /// The response that answers the request, having logged the error
    pub fn into_reply(self) -> Reply {
        match self {
            Self::Status(status, message) => {
                tracing::error!("{message}");
                get_failure_reply(status, message)
            }
            Self::Quoting(status, message) => get_failure_reply(status, message),
            Self::Validation(details) => {
                let details: Vec<Json> = details.iter().map(Detail::to_json).collect();
                // json.dumps writes no number that is not finite
                if details.iter().any(Json::has_non_finite) {
                    return Self::Unexpected("Out of range float values".to_owned()).into_reply();
                }
                get_failure_reply(StatusCode::UNPROCESSABLE_ENTITY, details)
            }
            Self::Circuit {
                message,
                circuit_index,
                line,
                column,
            } => get_failure_reply(
                StatusCode::UNPROCESSABLE_ENTITY,
                CircuitDetail {
                    message: &message,
                    circuit_index,
                    line,
                    column,
                },
            ),
            Self::Unexpected(message) => {
                tracing::error!("{message}");
                get_failure_reply(StatusCode::INTERNAL_SERVER_ERROR, "Unexpected server error")
            }
            Self::Internal(message) => {
                tracing::error!("{message}");
                Reply::text(StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error")
            }
        }
    }
}

impl From<DevicesError> for ApiError {
    fn from(error: DevicesError) -> Self {
        match error {
            DevicesError::NotFound(_) => not_found(error.to_string()),
            DevicesError::Db(error) => error.into(),
            error => Self::Unexpected(error.to_string()),
        }
    }
}

impl From<BookingError> for ApiError {
    fn from(error: BookingError) -> Self {
        let message = error.to_string();
        match error {
            BookingError::Refused(_) => unprocessable(message),
            BookingError::Conflict(_) => conflict(message),
            BookingError::Limit(_) => bad_request(message),
            BookingError::NotFound(_) => not_found(message),
            BookingError::Db(error) => error.into(),
            BookingError::Unexpected(_) => Self::Unexpected(message),
        }
    }
}

impl From<DbError> for ApiError {
    fn from(error: DbError) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        Self::Unexpected(error.to_string())
    }
}

impl From<std::io::Error> for ApiError {
    fn from(error: std::io::Error) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<JobError> for ApiError {
    fn from(error: JobError) -> Self {
        let message = error.to_string();
        match error {
            JobError::Exists(_) | JobError::Executing(_) | JobError::NotEncrypted(_) => {
                conflict(message)
            }
            JobError::NotFound(_) => not_found(message),
            JobError::AlreadyEnded(..) => Self::Status(StatusCode::NOT_ACCEPTABLE, message),
            JobError::Json(_) => Self::Unexpected(message),
            JobError::Db(_) | JobError::Io(_) => Self::Internal(message),
            JobError::Device(error) => error.into(),
        }
    }
}

impl From<CloudError> for ApiError {
    fn from(error: CloudError) -> Self {
        let message = error.to_string();
        match error {
            CloudError::Rejected(_) => Self::Status(StatusCode::BAD_GATEWAY, message),
            CloudError::Timeout(_) => Self::Status(StatusCode::GATEWAY_TIMEOUT, message),
        }
    }
}

impl From<UploadError> for ApiError {
    fn from(error: UploadError) -> Self {
        let message = error.to_string();
        match error {
            UploadError::InvalidCircuit {
                message,
                circuit_index,
                line,
                column,
            } => Self::Circuit {
                message,
                circuit_index,
                line,
                column,
            },
            UploadError::PulseNotAllowed => forbidden(message),
            UploadError::BeyondLimit(_) => bad_request(message),
            UploadError::Internal(_) => Self::Unexpected(message),
        }
    }
}

/// The response of the status whose body carries the detail
fn get_failure_reply<T: Serialize>(status: StatusCode, detail: T) -> Reply {
    match to_response(&Failure { detail }) {
        Ok(json) => Reply::json(status, json),
        Err(error) => ApiError::Internal(error.to_string()).into_reply(),
    }
}

#[cfg(test)]
mod tests {
    use crate::services::jobs::JobStatus;

    use super::*;

    #[test]
    fn errors_map_to_their_status_codes() {
        let message = String::new;
        let cases: Vec<(ApiError, u16)> = vec![
            (unauthorized(message()), 401),
            (forbidden(message()), 403),
            (not_found(message()), 404),
            (JobError::NotFound(message()).into(), 404),
            (
                JobError::AlreadyEnded(message(), JobStatus::Cancelled).into(),
                406,
            ),
            (conflict(message()), 409),
            (JobError::Exists(message()).into(), 409),
            (JobError::Executing(message()).into(), 409),
            (bad_request(message()), 400),
            (unprocessable(message()), 422),
            (ApiError::Unexpected(message()), 500),
            (ApiError::Internal(message()), 500),
            (CloudError::Rejected(message()).into(), 502),
            (CloudError::Timeout(message()).into(), 504),
        ];

        for (error, status) in cases {
            assert_eq!(error.into_reply().status.as_u16(), status);
        }
    }
}
