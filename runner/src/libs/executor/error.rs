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

//! Why the executor could not do what it was asked, and what a job says of it

use std::path::PathBuf;

use crate::libs::calibrator::CalibratorError;
use crate::libs::circuits::{CircuitError, DeviceError, SetupError};
use crate::libs::config::ConfigError;
use crate::libs::config::pyrepr::repr_of;
use crate::libs::results::ResultsError;

/// What a failed job says of an error that is not of its own making
pub const UNEXPECTED_ERROR: &str = "unexpected error during execution";

/// Why the executor could not do what it was asked
#[derive(Debug, thiserror::Error)]
pub enum ExecutorError {
    /// A circuit the device does not take, or one that could not be worked on
    #[error(transparent)]
    Circuit(#[from] CircuitError),
    #[error(transparent)]
    Setup(#[from] SetupError),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Device(#[from] DeviceError),
    #[error(transparent)]
    Results(#[from] ResultsError),
    #[error(transparent)]
    Calibrator(#[from] CalibratorError),
    #[error(transparent)]
    QraceControl(#[from] qrace_control::Error),
    /// A job that was cancelled before all of it had run
    #[error("the job was cancelled")]
    Cancelled,
    /// Instruments and a runner config that do not go together
    #[error("{0}")]
    Refused(String),
    #[error("{}: {error}", file.display())]
    Io {
        file: PathBuf,
        error: std::io::Error,
    },
}

impl ExecutorError {
    /// The error as Python's `repr` writes the exception it stands for
    pub fn repr(&self) -> String {
        let message = self.to_string();
        match self {
            // the runner's own, whose repr is its name and message
            Self::Circuit(_) => format!("UnsupportedCircuitError: {message}"),
            Self::QraceControl(_) => repr_of("ControlError", &message),
            Self::Calibrator(_) => repr_of("TunerError", &message),
            _ => repr_of("RuntimeError", &message),
        }
    }

    /// The error of a file that could not be read or written
    pub(crate) fn io(file: impl Into<PathBuf>, error: std::io::Error) -> Self {
        Self::Io {
            file: file.into(),
            error,
        }
    }

    /// The reason a job that failed of this gives: its own message where the job is at
    /// fault, as the Python backend's _fail_on_error
    pub fn failure_reason(&self) -> String {
        match self {
            Self::Circuit(error @ CircuitError::Unsupported(_)) => error.to_string(),
            Self::Config(error @ ConfigError::Invalid(_)) => error.to_string(),
            _ => UNEXPECTED_ERROR.to_owned(),
        }
    }
}
