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
//! The exception that the wrapper raises, which its Python defines.

use pyo3::prelude::*;
use qrace_cloud::{StartError, TokenError};
use qrace_cloud_client::{ClientError, ErrorKind};

/// The `CloudError` of an error of the client.
pub(crate) fn to_py_err(py: Python<'_>, error: &ClientError) -> PyErr {
    make_error(py, error.kind, &error.message)
}

/// A `CloudError` of a kind.
pub(crate) fn make_error(py: Python<'_>, kind: ErrorKind, message: &str) -> PyErr {
    let name = match kind {
        ErrorKind::InvalidInput => "INVALID_INPUT",
        ErrorKind::Unauthenticated => "UNAUTHENTICATED",
        ErrorKind::Forbidden => "FORBIDDEN",
        ErrorKind::NotFound => "NOT_FOUND",
        ErrorKind::Conflict => "CONFLICT",
        ErrorKind::TooManyRequests => "TOO_MANY_REQUESTS",
        ErrorKind::Unavailable => "UNAVAILABLE",
        ErrorKind::Io => "IO",
    };
    let make = || -> PyResult<PyErr> {
        let errors = py.import("qrace.cloud.errors")?;
        let kind = errors.getattr("ErrorKind")?.getattr(name)?;
        let error = errors.getattr("CloudError")?.call1((message, kind))?;
        Ok(PyErr::from_value(error))
    };
    make().unwrap_or_else(|error| error)
}

/// What kind of failure it is that a cloud does not start.
pub(crate) fn get_start_kind(error: &StartError) -> ErrorKind {
    match error {
        StartError::Logins(_) | StartError::Devices(_) | StartError::Mail(_) => {
            ErrorKind::InvalidInput
        }
        StartError::Key(_) | StartError::Files(_) => ErrorKind::Io,
        _ => ErrorKind::Unavailable,
    }
}

/// What kind of failure it is that no token is made.
pub(crate) fn get_token_kind(error: &TokenError) -> ErrorKind {
    match error {
        TokenError::NoEmail(_) | TokenError::Lifetime(_) => ErrorKind::InvalidInput,
        TokenError::ShutOut(_) => ErrorKind::Forbidden,
        _ => ErrorKind::Unavailable,
    }
}
