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

//! What the database tests share

#![allow(dead_code)]

use std::path::Path;

use qrace_backend_db::Db;
use sqlx::sqlite::SqlitePool;

/// A file of tests/fixtures/reference/db, recorded from the Python backend
pub fn reference(name: &str) -> String {
    let file = Path::new(env!("REPOSITORY_ROOT"))
        .join("tests/fixtures/reference/db")
        .join(name);
    std::fs::read_to_string(&file).expect("the recorded reference")
}

/// The URL of the SQLite database `name` in `folder`
pub fn url(folder: &Path, name: &str) -> String {
    format!("sqlite:///{}", folder.join(name).display())
}

/// Connects to a SQLite database, and gives its pool too, to query it directly
pub async fn connect(url: &str) -> (Db, SqlitePool) {
    let db = Db::connect(url).await.expect("a database");
    let Db::Sqlite(pool) = db.clone() else {
        panic!("a SQLite database");
    };
    (db, pool)
}

/// Every table and index, with the SQL that made it
pub async fn schema(pool: &SqlitePool) -> Vec<(String, Option<String>)> {
    sqlx::query_as("SELECT name, sql FROM sqlite_master ORDER BY name")
        .fetch_all(pool)
        .await
        .expect("the schema")
}
