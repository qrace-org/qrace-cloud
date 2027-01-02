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

//! Why something about an account is not done.

use crate::libs::db::DbError;
use crate::services::accounts::project_keys::Obstacle;

/// Why something about an account is not done. Its text is for the one who asked.
#[derive(Debug, thiserror::Error)]
pub enum AccountError {
    /// It does not exist, or the one who asks may not know that it does.
    #[error("there is no such {0}")]
    NotFound(&'static str),
    /// The one who asks is known, and may not do it.
    #[error("{0}")]
    Refused(String),
    /// The login was begun in another browser, or too long ago.
    #[error("this login was begun elsewhere or too long ago: sign in again")]
    OldLogin,
    /// Their email is that of a user who came with another provider.
    #[error("your email is that of a user who signs in another way: sign in as you did before")]
    OtherLogin,
    /// What was asked makes no sense.
    #[error("{0}")]
    Invalid(String),
    /// It cannot be done as things are.
    #[error("{0}")]
    Conflict(String),
    /// The provider that someone signs in with did not do its part.
    #[error("signing in with {provider} failed: {reason}")]
    Provider { provider: String, reason: String },
    /// It is in an encrypted project, which the one who asks cannot open.
    #[error("{}", .0.describe())]
    Closed(Obstacle),
    /// Something encrypted does not open, though the one who asks has the key: somebody has changed it.
    #[error("{0} cannot be decrypted")]
    Broken(String),
    #[error(transparent)]
    Database(#[from] DbError),
}

impl From<sqlx::Error> for AccountError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.into())
    }
}
