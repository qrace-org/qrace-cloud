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
//! Why a cloud did not do what it was asked.

/// What kind of failure it is, for a program to act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// What was asked makes no sense.
    InvalidInput,
    /// The token is none that the cloud knows, or it has ended.
    Unauthenticated,
    /// The user may not do that.
    Forbidden,
    /// There is no such thing, or none that the user may see.
    NotFound,
    /// It cannot be done as things are now.
    Conflict,
    /// Too much was asked in a short time.
    TooManyRequests,
    /// The cloud or the device cannot be reached now, or has a fault. It may work later.
    Unavailable,
    /// A file cannot be written.
    Io,
}

/// Why a cloud did not do what it was asked.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{message}")]
pub struct ClientError {
    pub kind: ErrorKind,
    /// In words, those of the cloud if it answered.
    pub message: String,
}

impl ClientError {
    /// An error of a kind.
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        let message = message.into();
        Self { kind, message }
    }

    /// The error that an answer with a status and a body stands for.
    pub(crate) fn from_answer(status: u16, body: &str) -> Self {
        let kind = match status {
            401 => ErrorKind::Unauthenticated,
            403 => ErrorKind::Forbidden,
            404 => ErrorKind::NotFound,
            // The request took too long on its way, and may be sent again.
            408 => ErrorKind::Unavailable,
            409 => ErrorKind::Conflict,
            429 => ErrorKind::TooManyRequests,
            400..500 => ErrorKind::InvalidInput,
            _ => ErrorKind::Unavailable,
        };
        let body: Option<serde_json::Value> = serde_json::from_str(body).ok();
        let detail = body.as_ref().and_then(|body| body["detail"].as_str());
        let message = match detail {
            Some(detail) => detail.to_owned(),
            None => format!("the address answers {status}, and not as a cloud does"),
        };
        Self { kind, message }
    }
}
