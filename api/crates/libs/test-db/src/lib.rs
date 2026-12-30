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

use sqlx::Executor;
use sqlx::postgres::{PgConnectOptions, PgPool};
use tempfile::TempDir;

const SERVER_VARIABLE: &str = "QRACE_CLOUD_TEST_POSTGRES";

/// An empty database. A file goes with it; one of a server stays until the server goes.
#[derive(Debug)]
pub struct TestDatabase {
    pub url: String,
    _folder: TempDir,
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
        Self {
            url,
            _folder: folder,
        }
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
