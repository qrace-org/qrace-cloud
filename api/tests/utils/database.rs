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

//! A database for each test: a file, or one of the server that `QRACE_CLOUD_TEST_POSTGRES` names, as
//! `scripts/test-postgres.sh` does.

use sqlx::postgres::{PgConnectOptions, PgPool};
use sqlx::{Executor, SqlitePool};
use tempfile::TempDir;

const SERVER_VARIABLE: &str = "QRACE_CLOUD_TEST_POSTGRES";

/// An empty database. A file goes with it; one of a server stays until the server goes.
#[derive(Debug)]
pub struct TestDatabase {
    pub url: String,
    folder: TempDir,
}

impl TestDatabase {
    /// Makes one that no other test has.
    ///
    /// # Panics
    ///
    /// If it cannot, which fails the test.
    pub async fn create() -> Self {
        let folder = tempfile::tempdir().expect("a folder");
        let url = match std::env::var(SERVER_VARIABLE) {
            // The name of the folder is one that no other test has.
            Ok(server) => {
                create_on_server(
                    &server,
                    folder.path().file_name().and_then(|name| name.to_str()),
                )
                .await
            }
            Err(_) => format!("sqlite://{}/cloud.db", folder.path().display()),
        };
        Self { url, folder }
    }

    /// Has SQLite drop what was deleted and not yet written over, once no program uses it. What is read of a server has none of that.
    pub async fn compact(&self) {
        if self.url.starts_with("postgres") {
            return;
        }
        let pool = SqlitePool::connect(&self.url).await.expect("the database");
        for statement in ["VACUUM", "PRAGMA wal_checkpoint(TRUNCATE)"] {
            pool.execute(statement).await.expect("a smaller database");
        }
        pool.close().await;
    }

    /// All that it has: the bytes of its files, with what is deleted and not yet written over, or the rows of each table of a server.
    pub async fn read(&self) -> Vec<(String, Vec<u8>)> {
        if self.url.starts_with("postgres") {
            return read_tables(&self.url).await;
        }
        let files = std::fs::read_dir(self.folder.path()).expect("the folder");
        let read = |file: std::fs::DirEntry| {
            let content = std::fs::read(file.path()).expect("a file");
            (file.file_name().to_string_lossy().into_owned(), content)
        };
        files.map(|file| read(file.expect("a file"))).collect()
    }
}

/// Creates an empty database on a PostgreSQL server, and gives its URL.
async fn create_on_server(server: &str, name: Option<&str>) -> String {
    let name = format!("test{}", name.expect("a name in letters").replace('.', "_"));
    let options: PgConnectOptions = server.parse().expect("the URL of a server");
    let pool = PgPool::connect_with(options).await.expect("the server");
    let statement = format!("CREATE DATABASE \"{name}\"");
    pool.execute(sqlx::AssertSqlSafe(statement))
        .await
        .expect("a new database");
    pool.close().await;
    format!("{}/{name}", server.trim_end_matches('/'))
}

async fn read_tables(url: &str) -> Vec<(String, Vec<u8>)> {
    let pool = PgPool::connect(url).await.expect("the database");
    let statement =
        "SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'public'";
    let names: Vec<String> = sqlx::query_scalar(statement)
        .fetch_all(&pool)
        .await
        .expect("the names of the tables");
    let mut tables = Vec::new();
    for name in names {
        // Value by value, as the text of a whole row has its quotes twice.
        let statement =
            format!("SELECT value FROM \"{name}\" t, json_each_text(to_json(t)) WHERE value <> ''");
        let values: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
            .fetch_all(&pool)
            .await
            .expect("the values");
        tables.push((name, values.join("\n").into_bytes()));
    }
    pool.close().await;
    tables
}
