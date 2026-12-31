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

//! The errors of the database

/// Why the database could not be used
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sql(#[from] sqlx::Error),
    /// JSON in a column that cannot be written or read
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("the database URL {0} is neither SQLite's nor PostgreSQL's")]
    UnsupportedUrl(String),
    /// worded as Alembic words it
    #[error("Can't locate revision identified by '{0}'")]
    UnknownRevision(String),
    #[error("bookings from before they were keyed by device need a device to go to")]
    NoMigratingDevice,
}

impl DbError {
    /// Whether a constraint, as of uniqueness, refused a row
    pub fn is_integrity_error(&self) -> bool {
        use sqlx::error::ErrorKind;

        matches!(
            self,
            Self::Sql(sqlx::Error::Database(error)) if !matches!(error.kind(), ErrorKind::Other)
        )
    }
}
