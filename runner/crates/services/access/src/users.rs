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

//! The users of the devices sharing a database, as MSS names them to the backend

use chrono::{DateTime, Utc};
use qrace_backend_db::sql::{Row, Value, page};
use qrace_backend_db::{Db, DbError};
use serde::Serialize;

/// The users' rows
const USER: &str = "SELECT id, name, email, is_admin FROM \"user\"";
const INSERT_USER: &str =
    "INSERT INTO \"user\" (id, name, email, is_admin) VALUES ($1, $2, $3, $4)";

/// A user, as MSS names them
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub is_admin: bool,
}

/// The user of the id, if there is one
pub async fn get(db: &Db, id: &str) -> Result<Option<User>, DbError> {
    let rows = db
        .fetch(&format!("{USER} WHERE id = $1"), &[id.into()])
        .await?;
    rows.first().map(read_user).transpose()
}

/// Gets the user of the id, or creates one of the name and email
pub async fn get_or_create(db: &Db, id: &str, email_domain: &str) -> Result<User, DbError> {
    let mut transaction = db.begin_immediate().await?;
    let rows = transaction
        .fetch(&format!("{USER} WHERE id = $1"), &[id.into()])
        .await?;
    if let Some(row) = rows.first() {
        return read_user(row);
    }
    let new = User {
        id: id.to_owned(),
        name: format!("User-{id}"),
        email: format!("{id}@{email_domain}.com"),
        is_admin: false,
    };
    transaction
        .execute(INSERT_USER, &list_user_values(&new))
        .await?;
    transaction.commit().await?;
    Ok(new)
}

/// Creates the user; false if one has its id or email already
pub async fn create(db: &Db, user: &User) -> Result<bool, DbError> {
    match db.execute(INSERT_USER, &list_user_values(user)).await {
        Ok(_) => Ok(true),
        Err(error) if error.is_integrity_error() => Ok(false),
        Err(error) => Err(error),
    }
}

/// A page of the users
pub async fn list(db: &Db, skip: i64, limit: Option<i64>) -> Result<Vec<User>, DbError> {
    let mut values = Vec::new();
    let clause = page(db, skip, limit, &mut values);
    let rows = db.fetch(&format!("{USER}{clause}"), &values).await?;
    rows.iter().map(read_user).collect()
}

/// Deletes the user and their bookings that end after `now`, and keeps their other
/// bookings without them, on every device sharing the database
pub async fn delete(db: &Db, id: &str, now: DateTime<Utc>) -> Result<(), DbError> {
    let mut transaction = db.begin_immediate().await?;
    transaction
        .execute(
            "DELETE FROM booking WHERE user_id = $1 AND end_utc > $2",
            &[id.into(), now.into()],
        )
        .await?;
    // the foreign key's ON DELETE SET NULL is off in SQLite
    transaction
        .execute(
            "UPDATE booking SET user_id = NULL WHERE user_id = $1",
            &[id.into()],
        )
        .await?;
    transaction
        .execute("DELETE FROM \"user\" WHERE id = $1", &[id.into()])
        .await?;
    transaction.commit().await
}

/// The user of a row
fn read_user(row: &Row) -> Result<User, DbError> {
    Ok(User {
        id: row.text(0)?,
        name: row.text(1)?,
        email: row.text(2)?,
        is_admin: row.bool(3)?,
    })
}

/// The values of the user's columns, in the order of the insert
fn list_user_values(user: &User) -> [Value; 4] {
    [
        (&user.id).into(),
        (&user.name).into(),
        (&user.email).into(),
        user.is_admin.into(),
    ]
}
