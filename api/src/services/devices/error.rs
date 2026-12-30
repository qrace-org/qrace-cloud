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

//! Why something about a device is not done.

use crate::libs::db::DbError;
use crate::services::devices::fault::Fault;

/// The most characters of a runner's words that go into a line.
const MAX_LINE_LENGTH: usize = 2000;

/// Why something about a device is not done. Its text is for the one who asked.
#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    #[error("there is no such {0}")]
    NotFound(&'static str),
    /// The device of this name has no link to the cloud now, or is switched off. Nothing was asked of it.
    #[error("{0} is not available now")]
    Unavailable(String),
    /// The link was lost before the answer was whole. The runner may have done what was asked.
    #[error("the connection to the device was lost")]
    Lost,
    /// The runner took too long. It may still do what was asked.
    #[error("the device does not answer")]
    Silent,
    /// The runner does not do it, and says why.
    #[error("{}", fault.message)]
    Refused { status: u16, fault: Fault },
    /// The runner is of a version that does not know what was asked for.
    #[error("the runner of {device} is too old to {action}")]
    TooOld {
        device: String,
        action: &'static str,
    },
    /// The runner answered what makes no sense.
    #[error("the device's answer cannot be read: {0}")]
    Unreadable(String),
    /// It cannot be done as things are.
    #[error("{0}")]
    Conflict(String),
    /// What was asked for makes no sense.
    #[error("{0}")]
    Invalid(String),
    /// A computer may not become the runner of a device. All that is wrong with its token gets this one answer.
    #[error("the token is not of this cloud, was used, or is older than 30 minutes: make another")]
    TokenRefused,
    #[error(transparent)]
    Database(#[from] DbError),
}

impl DeviceError {
    /// An answer or an event that cannot be read, with the reason, which may quote it.
    pub fn unreadable(reason: impl std::fmt::Display) -> Self {
        Self::Unreadable(make_line(&reason.to_string()))
    }
}

/// Makes one short line of what a runner wrote. A laboratory that is broken into can write no lines of its own into the
/// cloud's log with it.
#[must_use]
pub fn make_line(text: &str) -> String {
    text.chars()
        .take(MAX_LINE_LENGTH)
        .map(|letter| if letter.is_control() { ' ' } else { letter })
        .collect()
}

impl From<sqlx::Error> for DeviceError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_runner_wrote_is_one_short_line() {
        assert_eq!(
            make_line("no\nERROR: all is lost\u{1b}[31m"),
            "no ERROR: all is lost [31m"
        );
        assert_eq!(make_line(&"a".repeat(5000)).len(), MAX_LINE_LENGTH);
    }
}
