// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Why something about a file is not done.

use crate::libs::db::DbError;
use crate::services::accounts::AccountError;
use crate::services::devices::Fault;

/// Why something about a file is not done. Its text is for the one who asked.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("there is no such {0}")]
    NotFound(&'static str),
    /// What was sent makes no file.
    #[error("{0}")]
    Invalid(String),
    /// What was sent is no circuit.
    #[error("{}", .0.message)]
    Faulty(Fault),
    /// It cannot be done as things are.
    #[error("{0}")]
    Conflict(String),
    /// The changes that were asked for are not kept any more.
    #[error("the file has changed too much since: open it again")]
    Gone,
    /// The project that it is in is not open to the one who asked.
    #[error(transparent)]
    Project(#[from] AccountError),
    #[error(transparent)]
    Database(#[from] DbError),
}

impl From<sqlx::Error> for FileError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.into())
    }
}
