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
//! What a function did, and why it failed.

use std::cell::RefCell;
use std::ffi::{CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};

use qrace_cloud::{ConfigError, StartError, TokenError};
use qrace_cloud_client::{ClientError, ErrorKind};

// Each thread has its own last message. `RefCell` lets it be replaced through a shared reference, checking
// as it runs that no one is reading it then.
thread_local! {
    static LAST_ERROR_MESSAGE: RefCell<CString> = RefCell::new(CString::default());
}

/// What a function did: `QRACE_CLOUD_OK`, or why it failed, which `qrace_cloud_last_error_message` says.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
pub enum QraceCloudStatus {
    QRACE_CLOUD_OK = 0,
    /// What was asked makes no sense.
    QRACE_CLOUD_INVALID_INPUT = 1,
    /// The token is none that the cloud knows, or it has ended.
    QRACE_CLOUD_UNAUTHENTICATED = 2,
    /// The user may not do that.
    QRACE_CLOUD_FORBIDDEN = 3,
    /// There is no such thing, or none that the user may see.
    QRACE_CLOUD_NOT_FOUND = 4,
    /// It cannot be done as things are now.
    QRACE_CLOUD_CONFLICT = 5,
    /// Too much was asked in a short time.
    QRACE_CLOUD_TOO_MANY_REQUESTS = 6,
    /// The cloud, a device, or the database of a cloud to be started cannot be used now. It may work later.
    QRACE_CLOUD_UNAVAILABLE = 7,
    /// A file cannot be read or written.
    QRACE_CLOUD_IO_ERROR = 8,
    /// A fault in qrace-cloud itself.
    QRACE_CLOUD_INTERNAL_ERROR = 9,
}

/// Why a function failed.
pub(crate) struct Failure {
    pub status: QraceCloudStatus,
    pub message: String,
}

/// The reason the calling thread's last call failed. It is never null, and the library owns it: do not free
/// it. It is valid until the thread next calls the library, and a call that succeeds leaves it as it was.
#[unsafe(no_mangle)]
pub extern "C" fn qrace_cloud_last_error_message() -> *const c_char {
    LAST_ERROR_MESSAGE.with(|message| message.borrow().as_ptr())
}

/// Runs `action`, and turns what came of it into a status.
// A Rust panic may not unwind into C, so it is caught here; `AssertUnwindSafe` says that what it may have left part-way
// is safe to use after.
pub(crate) fn run(action: impl FnOnce() -> Result<(), Failure>) -> QraceCloudStatus {
    let failure = match catch_unwind(AssertUnwindSafe(action)) {
        Ok(Ok(())) => return QraceCloudStatus::QRACE_CLOUD_OK,
        Ok(Err(failure)) => failure,
        Err(_) => Failure {
            status: QraceCloudStatus::QRACE_CLOUD_INTERNAL_ERROR,
            message: "internal error: qrace-cloud panicked; please report this".to_owned(),
        },
    };
    // C strings end at the first zero byte, so a message cannot hold one.
    let message = CString::new(failure.message.replace('\0', " ")).unwrap_or_default();
    LAST_ERROR_MESSAGE.with(|last| *last.borrow_mut() = message);
    failure.status
}

impl Failure {
    /// What was asked makes no sense.
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self {
            status: QraceCloudStatus::QRACE_CLOUD_INVALID_INPUT,
            message: message.into(),
        }
    }

    /// A fault of qrace-cloud's own.
    pub(crate) fn internal(message: impl Into<String>) -> Self {
        Self {
            status: QraceCloudStatus::QRACE_CLOUD_INTERNAL_ERROR,
            message: message.into(),
        }
    }
}

impl From<ClientError> for Failure {
    /// What a cloud did not do keeps its kind.
    fn from(error: ClientError) -> Self {
        let status = match error.kind {
            ErrorKind::InvalidInput => QraceCloudStatus::QRACE_CLOUD_INVALID_INPUT,
            ErrorKind::Unauthenticated => QraceCloudStatus::QRACE_CLOUD_UNAUTHENTICATED,
            ErrorKind::Forbidden => QraceCloudStatus::QRACE_CLOUD_FORBIDDEN,
            ErrorKind::NotFound => QraceCloudStatus::QRACE_CLOUD_NOT_FOUND,
            ErrorKind::Conflict => QraceCloudStatus::QRACE_CLOUD_CONFLICT,
            ErrorKind::TooManyRequests => QraceCloudStatus::QRACE_CLOUD_TOO_MANY_REQUESTS,
            ErrorKind::Unavailable => QraceCloudStatus::QRACE_CLOUD_UNAVAILABLE,
            ErrorKind::Io => QraceCloudStatus::QRACE_CLOUD_IO_ERROR,
        };
        Self {
            status,
            message: error.message,
        }
    }
}

impl From<ConfigError> for Failure {
    /// A configuration that cannot be read is the caller's to correct.
    fn from(error: ConfigError) -> Self {
        Self::invalid(error.to_string())
    }
}

impl From<StartError> for Failure {
    /// Tells what the caller has to correct from what may work later.
    fn from(error: StartError) -> Self {
        let status = match error {
            StartError::Database(_)
            | StartError::Accounts(_)
            | StartError::Threads(_)
            | StartError::Listen(..) => QraceCloudStatus::QRACE_CLOUD_UNAVAILABLE,
            StartError::Logins(_) | StartError::Devices(_) | StartError::Mail(_) => {
                QraceCloudStatus::QRACE_CLOUD_INVALID_INPUT
            }
            StartError::Key(_) | StartError::Files(_) => QraceCloudStatus::QRACE_CLOUD_IO_ERROR,
        };
        Self {
            status,
            message: error.to_string(),
        }
    }
}

impl From<TokenError> for Failure {
    /// As for a cloud that does not start.
    fn from(error: TokenError) -> Self {
        let status = match error {
            TokenError::NoEmail(_) | TokenError::Lifetime(_) => {
                QraceCloudStatus::QRACE_CLOUD_INVALID_INPUT
            }
            TokenError::ShutOut(_) => QraceCloudStatus::QRACE_CLOUD_FORBIDDEN,
            TokenError::Threads(_) | TokenError::Accounts(_) | TokenError::Database(_) => {
                QraceCloudStatus::QRACE_CLOUD_UNAVAILABLE
            }
        };
        Self {
            status,
            message: error.to_string(),
        }
    }
}
