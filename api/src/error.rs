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

//! What a request gets that cannot be answered.

use std::time::Duration;

use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use utoipa::ToSchema;

use crate::libs::db::DbError;
use crate::services::accounts::AccountError;
use crate::services::devices::{DeviceError, Fault};
use crate::services::files::FileError;
use crate::services::jobs::JobError;
use crate::services::notices::NoticeError;

/// Why a request was not answered.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("there is no {0}")]
    NotFound(&'static str),
    /// It does not say who it is from, or what it shows is of no use, or no longer.
    #[error("sign in, or show a token that has not ended")]
    Unknown,
    /// The one who asks may not do it.
    #[error("{0}")]
    Forbidden(String),
    /// It is encrypted, and the one who asks has still to do something to open it.
    #[error("{0}")]
    Locked(&'static str),
    /// It cannot be done as things are.
    #[error("{0}")]
    Conflict(String),
    /// What it asks for was there once.
    #[error("{0}")]
    Gone(String),
    /// What it asks for makes no sense.
    #[error("{0}")]
    Invalid(String),
    /// Its body could not be read.
    #[error("{1}")]
    Rejected(StatusCode, String),
    /// Something is wrong with a circuit, as a device or the cloud says.
    #[error("{}", .1.message)]
    Faulty(StatusCode, Fault),
    /// A server that the cloud needs did not do its part.
    #[error("{0}")]
    BadGateway(String),
    /// A device cannot be reached now.
    #[error("{0}")]
    Unavailable(String),
    #[error("too many requests")]
    TooMany(Duration),
    /// A fault of the cloud, which is logged and not told.
    #[error(transparent)]
    Internal(DbError),
    /// Something encrypted that does not open, which is logged and not told either.
    #[error("{0} cannot be decrypted: somebody may have changed the database")]
    Broken(String),
    /// A fault with the files of the jobs, which is logged and not told either.
    #[error("the files of the jobs: {0}")]
    Files(String),
}

/// The body of every answer that is an error.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    /// What is wrong, for a person to read.
    pub detail: String,
    /// The place of the circuit that is at fault among those of its job, from 0, if one is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_index: Option<u64>,
    /// The line of its program, from 1, if it is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    /// The column of that line, from 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u64>,
}

impl From<DbError> for ApiError {
    fn from(error: DbError) -> Self {
        if error.is_of_value() {
            return Self::Invalid("it has a character or a number that cannot be kept".to_owned());
        }
        Self::Internal(error)
    }
}

impl From<AccountError> for ApiError {
    fn from(error: AccountError) -> Self {
        match error {
            AccountError::NotFound(what) => Self::NotFound(what),
            AccountError::Refused(reason) => Self::Forbidden(reason),
            AccountError::OldLogin | AccountError::OtherLogin => Self::Forbidden(error.to_string()),
            AccountError::Invalid(reason) => Self::Invalid(reason),
            AccountError::Conflict(reason) => Self::Conflict(reason),
            AccountError::Provider { provider, reason } => {
                // The reason is for the operator, who can do something about it.
                tracing::error!("signing in with {provider} failed: {reason}");
                Self::BadGateway(format!(
                    "signing in with {provider} does not work now: try again later"
                ))
            }
            AccountError::Closed(obstacle) => Self::Locked(obstacle.describe()),
            AccountError::Broken(what) => Self::Broken(what),
            AccountError::Database(error) => error.into(),
        }
    }
}

impl From<DeviceError> for ApiError {
    fn from(error: DeviceError) -> Self {
        match error {
            DeviceError::NotFound(what) => Self::NotFound(what),
            DeviceError::Unavailable(_) | DeviceError::Lost | DeviceError::Silent => {
                Self::Unavailable(error.to_string())
            }
            DeviceError::Refused { status, fault } => match StatusCode::from_u16(status) {
                // What the user asked for is wrong, and the device says how.
                Ok(status) if matches!(status.as_u16(), 400 | 404 | 409 | 422 | 429 | 503) => {
                    Self::Faulty(status, fault)
                }
                _ => {
                    tracing::error!(
                        "a device refused the cloud with {status}: {}",
                        fault.message
                    );
                    Self::BadGateway("the device does not do that now".to_owned())
                }
            },
            DeviceError::TooOld { .. } => Self::BadGateway(error.to_string()),
            DeviceError::Unreadable(_) => {
                tracing::error!("{error}");
                Self::BadGateway("the device's answer cannot be read".to_owned())
            }
            DeviceError::Conflict(reason) => Self::Conflict(reason),
            DeviceError::Invalid(reason) => Self::Invalid(reason),
            DeviceError::TokenRefused => Self::Forbidden(error.to_string()),
            DeviceError::Database(error) => error.into(),
        }
    }
}

impl From<JobError> for ApiError {
    fn from(error: JobError) -> Self {
        match error {
            JobError::NotFound("job") => Self::NotFound("such job"),
            JobError::NotFound(what) => Self::NotFound(what),
            JobError::Conflict(reason) => Self::Conflict(reason),
            JobError::Rejected(fault) => Self::Faulty(StatusCode::BAD_REQUEST, fault),
            JobError::Device(error) => error.into(),
            JobError::Gone => Self::Gone(error.to_string()),
            JobError::Locked(why) => Self::Locked(why),
            JobError::Broken(what) => Self::Broken(what),
            JobError::File(error) => Self::Files(error.to_string()),
            JobError::Database(error) => error.into(),
        }
    }
}

impl From<FileError> for ApiError {
    fn from(error: FileError) -> Self {
        match error {
            FileError::NotFound("file") => Self::NotFound("such file"),
            FileError::NotFound("version") => Self::NotFound("such version"),
            FileError::NotFound("folder") => Self::NotFound("such folder"),
            FileError::NotFound(what) => Self::NotFound(what),
            FileError::Invalid(reason) => Self::Invalid(reason),
            FileError::Faulty(fault) => Self::Faulty(StatusCode::UNPROCESSABLE_ENTITY, fault),
            FileError::Conflict(reason) => Self::Conflict(reason),
            FileError::Gone => Self::Gone(error.to_string()),
            FileError::Project(error) => error.into(),
            FileError::Database(error) => error.into(),
        }
    }
}

impl From<NoticeError> for ApiError {
    fn from(error: NoticeError) -> Self {
        match error {
            NoticeError::NotFound => Self::NotFound("such notice"),
            NoticeError::Database(error) => error.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Unknown => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::Locked(_) => StatusCode::LOCKED,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Gone(_) => StatusCode::GONE,
            Self::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Rejected(status, _) | Self::Faulty(status, _) => status,
            Self::BadGateway(_) => StatusCode::BAD_GATEWAY,
            Self::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::TooMany(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal(_) | Self::Broken(_) | Self::Files(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        let detail = if status == StatusCode::INTERNAL_SERVER_ERROR {
            tracing::error!("{self}");
            "the cloud has a fault, which its operator can read in its log".to_owned()
        } else {
            self.to_string()
        };
        let (fault, wait) = match self {
            Self::Faulty(_, fault) => (fault, None),
            Self::TooMany(wait) => (Fault::default(), Some(wait)),
            _ => (Fault::default(), None),
        };
        let body = ErrorBody {
            detail,
            circuit_index: fault.circuit_index,
            line: fault.line,
            column: fault.column,
        };
        let mut response = (status, Json(body)).into_response();
        if let Some(wait) = wait {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(wait.as_secs() + 1));
        }
        response
    }
}
