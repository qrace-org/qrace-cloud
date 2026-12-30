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

//! Statements run alike on SQLite and PostgreSQL, whose values the two keep differently

use chrono::{DateTime, NaiveDateTime, Utc};
use sqlx::postgres::{PgArguments, PgRow, Postgres};
use sqlx::query::Query;
use sqlx::sqlite::{Sqlite, SqliteRow};
use sqlx::{AssertSqlSafe, Row as _};

use crate::libs::db::{Db, DbError, ImmediateTransaction, time};

/// A value of a statement's parameter, `$1` and on
#[derive(Debug, Clone)]
pub enum Value {
    // an `Option` that is `None` is stored as SQL's NULL
    Text(Option<String>),
    Int(Option<i64>),
    Float(Option<f64>),
    Bool(bool),
    Time(Option<DateTime<Utc>>),
}

/// A row of a result, read by the position of its columns
pub enum Row {
    Sqlite(SqliteRow),
    Postgres(PgRow),
}

// Each `From` lets a statement's values be written as `value.into()`.
impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(Some(value.to_owned()))
    }
}

impl From<&String> for Value {
    fn from(value: &String) -> Self {
        Self::Text(Some(value.clone()))
    }
}

impl From<Option<&str>> for Value {
    fn from(value: Option<&str>) -> Self {
        match value {
            Some(value) => Self::Text(Some(value.to_owned())),
            None => Self::Text(None),
        }
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Int(Some(value))
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Float(Some(value))
    }
}

impl From<Option<f64>> for Value {
    fn from(value: Option<f64>) -> Self {
        Self::Float(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<DateTime<Utc>> for Value {
    fn from(value: DateTime<Utc>) -> Self {
        Self::Time(Some(value))
    }
}

impl From<Option<DateTime<Utc>>> for Value {
    fn from(value: Option<DateTime<Utc>>) -> Self {
        Self::Time(value)
    }
}

impl Row {
    /// The text of a column, none if it is NULL
    pub fn opt_text(&self, index: usize) -> Result<Option<String>, DbError> {
        Ok(match self {
            Self::Sqlite(row) => row.try_get(index)?,
            Self::Postgres(row) => row.try_get(index)?,
        })
    }

    /// The text in the column, which may not be NULL
    pub fn text(&self, index: usize) -> Result<String, DbError> {
        Ok(match self {
            Self::Sqlite(row) => row.try_get(index)?,
            Self::Postgres(row) => row.try_get(index)?,
        })
    }

    /// The integer of a column
    pub fn int(&self, index: usize) -> Result<i64, DbError> {
        match self {
            Self::Sqlite(row) => Ok(row.try_get(index)?),
            Self::Postgres(row) => read_postgres_int(row, index),
        }
    }

    /// The number of a column, none if it is NULL
    pub fn opt_float(&self, index: usize) -> Result<Option<f64>, DbError> {
        Ok(match self {
            Self::Sqlite(row) => row.try_get(index)?,
            Self::Postgres(row) => row.try_get(index)?,
        })
    }

    /// The number of a column
    pub fn float(&self, index: usize) -> Result<f64, DbError> {
        Ok(match self {
            Self::Sqlite(row) => row.try_get(index)?,
            Self::Postgres(row) => row.try_get(index)?,
        })
    }

    /// The truth value of a column
    pub fn bool(&self, index: usize) -> Result<bool, DbError> {
        Ok(match self {
            Self::Sqlite(row) => row.try_get(index)?,
            Self::Postgres(row) => row.try_get(index)?,
        })
    }

    /// The time of a column, none if it is NULL
    pub fn opt_time(&self, index: usize) -> Result<Option<DateTime<Utc>>, DbError> {
        match self {
            Self::Sqlite(row) => read_sqlite_time(row, index),
            Self::Postgres(row) => read_postgres_time(row, index),
        }
    }

    /// The time in the column, which may not be NULL
    pub fn time(&self, index: usize) -> Result<DateTime<Utc>, DbError> {
        match self.opt_time(index)? {
            Some(time) => Ok(time),
            None => Err(DbError::Sql(sqlx::Error::Decode(
                "a time is missing".into(),
            ))),
        }
    }
}

impl Db {
    /// Locks the row a claim takes, which PostgreSQL needs beside the immediate
    /// transaction, whose lock only other claims take
    pub fn for_update(&self) -> &'static str {
        match self {
            Self::Sqlite(_) => "",
            Self::Postgres(_) => " FOR UPDATE SKIP LOCKED",
        }
    }

    /// Runs the statement and gives the number of rows it changed
    pub async fn execute(&self, sql: &str, values: &[Value]) -> Result<u64, DbError> {
        Ok(match self {
            Self::Sqlite(pool) => bind_sqlite_values(sql, values)
                .execute(pool)
                .await?
                .rows_affected(),
            Self::Postgres(pool) => bind_postgres_values(sql, values)
                .execute(pool)
                .await?
                .rows_affected(),
        })
    }

    /// Runs the query and gives its rows
    pub async fn fetch(&self, sql: &str, values: &[Value]) -> Result<Vec<Row>, DbError> {
        Ok(match self {
            Self::Sqlite(pool) => bind_sqlite_values(sql, values)
                .fetch_all(pool)
                .await?
                .into_iter()
                .map(Row::Sqlite)
                .collect(),
            Self::Postgres(pool) => bind_postgres_values(sql, values)
                .fetch_all(pool)
                .await?
                .into_iter()
                .map(Row::Postgres)
                .collect(),
        })
    }
}

impl ImmediateTransaction {
    /// Runs the statement in the transaction and gives the number of rows it changed
    pub async fn execute(&mut self, sql: &str, values: &[Value]) -> Result<u64, DbError> {
        Ok(match self {
            Self::Sqlite(transaction) => bind_sqlite_values(sql, values)
                .execute(&mut **transaction)
                .await?
                .rows_affected(),
            Self::Postgres(transaction) => bind_postgres_values(sql, values)
                .execute(&mut **transaction)
                .await?
                .rows_affected(),
        })
    }

    /// Runs the query in the transaction and gives its rows
    pub async fn fetch(&mut self, sql: &str, values: &[Value]) -> Result<Vec<Row>, DbError> {
        Ok(match self {
            Self::Sqlite(transaction) => bind_sqlite_values(sql, values)
                .fetch_all(&mut **transaction)
                .await?
                .into_iter()
                .map(Row::Sqlite)
                .collect(),
            Self::Postgres(transaction) => bind_postgres_values(sql, values)
                .fetch_all(&mut **transaction)
                .await?
                .into_iter()
                .map(Row::Postgres)
                .collect(),
        })
    }
}

/// The LIMIT and OFFSET of a query that may have neither, their values added to `values`
///
/// SQLite takes a negative limit as none, and a negative offset as 0, as the Python
/// runner's queries leave them to it; PostgreSQL refuses both, as it does the Python's.
pub fn page(db: &Db, skip: i64, limit: Option<i64>, values: &mut Vec<Value>) -> String {
    let mut clause = String::new();
    let limit = match (db, limit) {
        (Db::Sqlite(_), None) => Some(-1),
        (_, limit) => limit,
    };
    if let Some(limit) = limit {
        values.push(limit.into());
        clause += &format!(" LIMIT ${}", values.len());
    }
    values.push(skip.into());
    clause += &format!(" OFFSET ${}", values.len());
    clause
}

/// The integer of a PostgreSQL column, 64 or 32 bits wide
fn read_postgres_int(row: &PgRow, index: usize) -> Result<i64, DbError> {
    // the sequences the Python backend makes are 32 bits wide in PostgreSQL
    match row.try_get::<i64, _>(index) {
        Ok(value) => Ok(value),
        Err(_) => Ok(row.try_get::<i32, _>(index)?.into()),
    }
}

/// The time of a SQLite column, which keeps it as text
fn read_sqlite_time(row: &SqliteRow, index: usize) -> Result<Option<DateTime<Utc>>, DbError> {
    let Some(text) = row.try_get::<Option<String>, _>(index)? else {
        return Ok(None);
    };
    match time::from_sqlite(&text) {
        Ok(time) => Ok(Some(time)),
        // `Box`: sqlx keeps an error of any type, on the heap
        Err(error) => Err(DbError::Sql(sqlx::Error::Decode(Box::new(error)))),
    }
}

/// The time of a PostgreSQL column, which keeps it without a zone, in UTC
fn read_postgres_time(row: &PgRow, index: usize) -> Result<Option<DateTime<Utc>>, DbError> {
    match row.try_get::<Option<NaiveDateTime>, _>(index)? {
        Some(naive) => Ok(Some(naive.and_utc())),
        None => Ok(None),
    }
}

/// The statement with its values bound as SQLite keeps them
// `'static`: the query owns copies of the statement and the values, so borrows neither
fn bind_sqlite_values(
    sql: &str,
    values: &[Value],
) -> Query<'static, Sqlite, sqlx::sqlite::SqliteArguments> {
    let mut query = sqlx::query(AssertSqlSafe(sql.to_owned()));
    for value in values {
        query = match value.clone() {
            Value::Text(value) => query.bind(value),
            Value::Int(value) => query.bind(value),
            Value::Float(value) => query.bind(value),
            Value::Bool(value) => query.bind(value),
            Value::Time(value) => query.bind(value.map(time::to_sqlite)),
        };
    }
    query
}

/// The statement with its values bound as PostgreSQL keeps them
fn bind_postgres_values(sql: &str, values: &[Value]) -> Query<'static, Postgres, PgArguments> {
    let mut query = sqlx::query(AssertSqlSafe(sql.to_owned()));
    for value in values {
        query = match value.clone() {
            Value::Text(value) => query.bind(value),
            Value::Int(value) => query.bind(value),
            Value::Float(value) => query.bind(value),
            Value::Bool(value) => query.bind(value),
            Value::Time(value) => query.bind(value.map(|time| time.naive_utc())),
        };
    }
    query
}
