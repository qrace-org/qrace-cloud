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

//! Why something about a job is not done.

use crate::libs::db::DbError;
use crate::services::accounts::AccountError;
use crate::services::devices::{DeviceError, Fault};

/// Why something about a job is not done. Its text is for the one who asked.
#[derive(Debug, thiserror::Error)]
pub enum JobError {
    #[error("there is no such {0}")]
    NotFound(&'static str),
    /// It cannot be done as things are.
    #[error("{0}")]
    Conflict(String),
    /// The device does not run such a job.
    #[error("{}", .0.message)]
    Rejected(Fault),
    #[error(transparent)]
    Device(DeviceError),
    /// It was encrypted, and what opened it is gone.
    #[error("the project of the job was deleted, and with it what opens the job")]
    Gone,
    /// It is encrypted, and what the one who asks has does not open it.
    #[error("{0}")]
    Locked(&'static str),
    /// Something encrypted that no key opens, as if somebody had changed the database.
    #[error("{0} cannot be decrypted")]
    Broken(String),
    #[error("the files of the jobs: {0}")]
    File(#[from] std::io::Error),
    #[error(transparent)]
    Database(#[from] DbError),
}

impl From<sqlx::Error> for JobError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.into())
    }
}

impl From<DeviceError> for JobError {
    fn from(error: DeviceError) -> Self {
        match error {
            DeviceError::Database(error) => Self::Database(error),
            error => Self::Device(error),
        }
    }
}

impl From<AccountError> for JobError {
    fn from(error: AccountError) -> Self {
        match error {
            AccountError::Database(error) => Self::Database(error),
            AccountError::NotFound(what) => Self::NotFound(what),
            AccountError::Broken(what) => Self::Broken(what),
            error => Self::Conflict(error.to_string()),
        }
    }
}
