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

//! Connecting to the database

use std::str::FromStr;
use std::time::Duration;

use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions};
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};
use sqlx::{Postgres, Sqlite, Transaction};

use crate::libs::db::DbError;

/// the key of the PostgreSQL advisory lock that immediate transactions take, "qrb_imme" in
/// ASCII
const IMMEDIATE_LOCK_KEY: i64 = 0x7172_625F_696D_6D65;
/// how long a SQLite statement waits for another to finish writing
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// A device's database, with a pool of connections to it
#[derive(Debug, Clone)]
pub enum Db {
    Sqlite(SqlitePool),
    Postgres(PgPool),
}

/// A transaction that holds the database's write lock from its beginning
#[derive(Debug)]
pub enum ImmediateTransaction {
    // `'static`: it owns its connection from the pool, so borrows nothing
    Sqlite(Transaction<'static, Sqlite>),
    Postgres(Transaction<'static, Postgres>),
}

impl Db {
    /// Connects to the database of the URL, as SQLAlchemy writes it, e.g.
    /// `sqlite:////var/lib/qrace-runner/booking.db` or `postgresql://user@host/name`
    ///
    /// A SQLite file is created if missing. It is written ahead to a log, synced at
    /// checkpoints rather than at every commit, and its foreign keys are not enforced, as the
    /// Python backend leaves them.
    pub async fn connect(url: &str) -> Result<Self, DbError> {
        let Some((scheme, rest)) = url.split_once("://") else {
            return Err(DbError::UnsupportedUrl(url.to_owned()));
        };
        match get_dialect(scheme) {
            "sqlite" => connect_sqlite(get_sqlite_path(rest)).await,
            "postgresql" => connect_postgres(rest).await,
            _ => Err(DbError::UnsupportedUrl(url.to_owned())),
        }
    }

    /// Begins a transaction that takes the database's write lock at once, so that what it
    /// reads cannot change before it writes, even from another process: on SQLite, SQLite's
    /// own; on PostgreSQL, one that only these transactions take, held to their end
    pub async fn begin_immediate(&self) -> Result<ImmediateTransaction, DbError> {
        match self {
            Self::Sqlite(pool) => begin_sqlite(pool).await,
            Self::Postgres(pool) => begin_postgres(pool).await,
        }
    }

    /// Closes every connection of the pool
    pub async fn close(&self) {
        match self {
            Self::Sqlite(pool) => pool.close().await,
            Self::Postgres(pool) => pool.close().await,
        }
    }
}

impl ImmediateTransaction {
    /// Writes what the transaction did, and releases the lock
    pub async fn commit(self) -> Result<(), DbError> {
        match self {
            Self::Sqlite(transaction) => transaction.commit().await?,
            Self::Postgres(transaction) => transaction.commit().await?,
        }
        Ok(())
    }

    /// Undoes what the transaction did, and releases the lock
    pub async fn rollback(self) -> Result<(), DbError> {
        match self {
            Self::Sqlite(transaction) => transaction.rollback().await?,
            Self::Postgres(transaction) => transaction.rollback().await?,
        }
        Ok(())
    }
}

/// The dialect of a URL's scheme, which SQLAlchemy may follow with a driver, as in
/// `sqlite+aiosqlite`
fn get_dialect(scheme: &str) -> &str {
    match scheme.split_once('+') {
        Some((dialect, _driver)) => dialect,
        None => scheme,
    }
}

/// The file of a SQLite URL, from what follows `://`, without its parameters
fn get_sqlite_path(rest: &str) -> &str {
    let path = match rest.split_once('?') {
        Some((path, _parameters)) => path,
        None => rest,
    };
    match path.strip_prefix('/') {
        Some(path) => path,
        None => path,
    }
}

/// Connects to a SQLite file, or to a database in memory for an empty path or `:memory:`
async fn connect_sqlite(path: &str) -> Result<Db, DbError> {
    let options = SqliteConnectOptions::new()
        .foreign_keys(false)
        .busy_timeout(BUSY_TIMEOUT)
        .synchronous(SqliteSynchronous::Normal);
    let pool = if matches!(path, "" | ":memory:") {
        connect_memory(options).await?
    } else {
        connect_file(options, path).await?
    };
    Ok(Db::Sqlite(pool))
}

/// A pool of one connection to a database in memory, which is kept open
async fn connect_memory(options: SqliteConnectOptions) -> Result<SqlitePool, DbError> {
    // each connection of a database in memory would else be of its own
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(options.in_memory(true))
        .await?;
    Ok(pool)
}

/// A pool of connections to a database file, written ahead to a log
async fn connect_file(options: SqliteConnectOptions, path: &str) -> Result<SqlitePool, DbError> {
    let options = options
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal);
    let pool = SqlitePoolOptions::new().connect_with(options).await?;
    Ok(pool)
}

/// Connects to a PostgreSQL database, from what follows `://` of its URL
async fn connect_postgres(rest: &str) -> Result<Db, DbError> {
    let options = PgConnectOptions::from_str(&format!("postgresql://{rest}"))?;
    let pool = PgPoolOptions::new().connect_with(options).await?;
    Ok(Db::Postgres(pool))
}

/// Begins SQLite's own immediate transaction
async fn begin_sqlite(pool: &SqlitePool) -> Result<ImmediateTransaction, DbError> {
    let transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
    Ok(ImmediateTransaction::Sqlite(transaction))
}

/// Begins a PostgreSQL transaction and takes the advisory lock of immediate transactions
async fn begin_postgres(pool: &PgPool) -> Result<ImmediateTransaction, DbError> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(IMMEDIATE_LOCK_KEY)
        .execute(&mut *transaction)
        .await?;
    Ok(ImmediateTransaction::Postgres(transaction))
}
