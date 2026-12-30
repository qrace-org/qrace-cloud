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

//! The database of a cloud: SQLite for a small one, PostgreSQL for a busy one.
//!
//! The same statements run on both. So a table has columns of `TEXT`, `BIGINT`, `DOUBLE PRECISION` and `BLOB`/`BYTEA` only:
//! a time is a `BIGINT` of milliseconds since 1970, and what is true or false is a `BIGINT` of 1 or 0.

pub mod time;

use sqlx::any::{AnyPoolOptions, install_default_drivers};
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::{Any, AnyPool, Transaction};

static MIGRATIONS: Migrator = sqlx::migrate!();

/// Why the database cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    /// The URL is of another kind of database.
    #[error(
        "{0:?} is no URL of a database: write it as sqlite://<file> or postgresql://<user>@<host>/<name>"
    )]
    UnsupportedUrl(String),
    /// The tables could not be brought up to date.
    #[error("the database cannot be migrated: {0}")]
    Migrate(#[from] MigrateError),
    /// The database refused a statement, or is gone.
    #[error("the database: {0}")]
    Sqlx(#[from] sqlx::Error),
}

impl DbError {
    /// Whether a value is at fault that no such database keeps, and trying again does not help.
    #[must_use]
    pub fn is_of_value(&self) -> bool {
        /// Of the errors about data, in the SQL standard.
        const DATA_EXCEPTIONS: &str = "22";
        let Self::Sqlx(sqlx::Error::Database(error)) = self else {
            return false;
        };
        error
            .code()
            .is_some_and(|code| code.len() == 5 && code.starts_with(DATA_EXCEPTIONS))
    }
}

/// A pool of connections to the database of a cloud.
#[derive(Debug, Clone)]
pub struct Db {
    pool: AnyPool,
    is_sqlite: bool,
}

impl Db {
    /// Connects to a database and brings its tables up to date. A SQLite file is created if there is none.
    ///
    /// # Errors
    ///
    /// Fails if the URL is of no database that is supported, or if the database cannot be reached or migrated.
    pub async fn connect(url: &str) -> Result<Self, DbError> {
        install_default_drivers();
        let is_sqlite = url.starts_with("sqlite:");
        if !is_sqlite && !url.starts_with("postgres:") && !url.starts_with("postgresql:") {
            return Err(DbError::UnsupportedUrl(hide_password(url)));
        }
        let pool = if is_sqlite {
            connect_sqlite(url).await?
        } else {
            AnyPool::connect(url).await?
        };
        MIGRATIONS.run(&pool).await?;
        Ok(Self { pool, is_sqlite })
    }

    /// The pool, to run a single statement on.
    #[must_use]
    pub fn pool(&self) -> &AnyPool {
        &self.pool
    }

    /// Begins a transaction, which is undone unless it is committed.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be reached, or is busy for too long.
    pub async fn begin(&self) -> Result<Transaction<'static, Any>, DbError> {
        // SQLite refuses to write in a transaction that has read what another has changed since. Taking the lock at once
        // makes the second wait instead.
        let begin = if self.is_sqlite {
            "BEGIN IMMEDIATE"
        } else {
            "BEGIN"
        };
        Ok(self.pool.begin_with(begin).await?)
    }

    /// Asks the database for nothing, to see that it answers.
    ///
    /// # Errors
    ///
    /// Fails if it does not.
    pub async fn ping(&self) -> Result<(), DbError> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    /// Closes the connections, once what runs on them has ended.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}

/// Opens a file whose readers do not wait for its writer.
async fn connect_sqlite(url: &str) -> Result<AnyPool, DbError> {
    let separator = if url.contains('?') { '&' } else { '?' };
    let pool = AnyPoolOptions::new()
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::raw_sql("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(&format!("{url}{separator}mode=rwc"))
        .await?;
    Ok(pool)
}

/// The URL without what may be a password, for a message that ends in a log.
fn hide_password(url: &str) -> String {
    match (url.split_once("://"), url.rsplit_once('@')) {
        (Some((scheme, _)), Some((_, host))) => format!("{scheme}://…@{host}"),
        _ => url.to_owned(),
    }
}
