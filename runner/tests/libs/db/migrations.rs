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

//! The migrations make the schema that the Python backend's Alembic revisions made, recorded in
//! tests/fixtures/reference/db, and upgrade the databases it left

use std::collections::BTreeMap;

use qrace_runner::libs::db;
use qrace_runner::libs::db::{DbError, HEAD, current_revision, migrate, upgrade_to};
use sqlx::AssertSqlSafe;

use crate::utils::database::{connect, reference, schema, url};

const REVISIONS: [&str; 14] = [
    "0001", "0002", "0003", "0004", "0005", "0006", "0007", "0008", "0009", "0010", "0011", "0012",
    "0013", "0014",
];

#[tokio::test]
async fn each_revision_makes_the_schema_alembic_made() {
    type Schema = Vec<(String, Option<String>)>;
    let schemas: BTreeMap<String, Schema> =
        serde_json::from_str(&reference("schemas.json")).unwrap();
    let folder = tempfile::tempdir().unwrap();
    for revision in REVISIONS {
        let url = url(folder.path(), &format!("{revision}.db"));
        let (db, pool) = connect(&url).await;

        upgrade_to(&db, revision, Some("alpha")).await.unwrap();

        assert_eq!(schema(&pool).await, schemas[revision], "{revision}");
        assert_eq!(
            current_revision(&db).await.unwrap().as_deref(),
            Some(revision)
        );
    }
}

#[tokio::test]
async fn a_database_from_before_alembic_is_upgraded_with_its_rows() {
    let folder = tempfile::tempdir().unwrap();
    let url = url(folder.path(), "qrace-runner.db");
    let (db, pool) = connect(&url).await;
    upgrade_to(&db, "0001", None).await.unwrap();
    sqlx::query(
        "INSERT INTO user (id, name, email, is_admin, password) \
         VALUES ('u1', 'Ada', 'ada@example.com', 0, '')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("DROP TABLE alembic_version")
        .execute(&pool)
        .await
        .unwrap();

    migrate(&db, None).await.unwrap();

    let columns: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info('user')")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(!columns.contains(&"password".to_owned()));
    let email: String = sqlx::query_scalar("SELECT email FROM user WHERE id = 'u1'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(email, "ada@example.com");
    assert_eq!(current_revision(&db).await.unwrap().as_deref(), Some(HEAD));
}

#[tokio::test]
async fn bookings_from_before_they_were_keyed_by_device_go_to_the_migrating_one() {
    let folder = tempfile::tempdir().unwrap();
    let url = url(folder.path(), "qrace-runner.db");
    let (db, pool) = connect(&url).await;
    upgrade_to(&db, "0009", None).await.unwrap();
    sqlx::query(
        "INSERT INTO booking (id, user_id, start_utc, end_utc, total_duration) \
         VALUES ('b1', NULL, '2026-11-10 10:00:00', '2026-11-10 11:00:00', 3600)",
    )
    .execute(&pool)
    .await
    .unwrap();

    // with no device to give them to, nothing is changed
    let error = migrate(&db, None).await.unwrap_err();
    assert!(matches!(error, DbError::NoMigratingDevice), "{error}");
    assert_eq!(
        current_revision(&db).await.unwrap().as_deref(),
        Some("0009")
    );

    migrate(&db, Some("alpha")).await.unwrap();

    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM booking WHERE device_name = ?")
        .bind("alpha")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(ids, ["b1"]);
}

/// An event that a cloud has not taken yet would otherwise never reach it
#[tokio::test]
async fn an_event_kept_for_a_cloud_is_kept_on() {
    let folder = tempfile::tempdir().unwrap();
    let url = url(folder.path(), "qrace-runner.db");
    let (db, pool) = connect(&url).await;
    upgrade_to(&db, "0012", Some("alpha")).await.unwrap();
    sqlx::query(
        "INSERT INTO mss_event (id, device_name, name, data) \
         VALUES ('e1', 'alpha', 'job_updated', '{}')",
    )
    .execute(&pool)
    .await
    .unwrap();

    migrate(&db, None).await.unwrap();

    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM cloud_event")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(ids, ["e1"]);
}

#[tokio::test]
async fn an_unknown_revision_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let url = url(folder.path(), "qrace-runner.db");
    let (db, pool) = connect(&url).await;
    migrate(&db, None).await.unwrap();
    sqlx::query("UPDATE alembic_version SET version_num = '9999'")
        .execute(&pool)
        .await
        .unwrap();

    let error = migrate(&db, None).await.unwrap_err();

    assert_eq!(
        error.to_string(),
        "Can't locate revision identified by '9999'"
    );
}

#[tokio::test]
async fn migrations_of_one_database_from_several_connections_all_succeed() {
    let folder = tempfile::tempdir().unwrap();
    let url = url(folder.path(), "qrace-runner.db");
    let (first, _) = connect(&url).await;
    let (second, _) = connect(&url).await;

    let outcomes = tokio::join!(migrate(&first, None), migrate(&second, None));

    outcomes.0.unwrap();
    outcomes.1.unwrap();
}

#[tokio::test]
async fn rust_reads_a_database_python_migrated_and_wrote() {
    let folder = tempfile::tempdir().unwrap();
    let url = url(folder.path(), "qrace-runner.db");
    let (db, pool) = connect(&url).await;
    sqlx::raw_sql(AssertSqlSafe(reference("written-by-python.sql")))
        .execute(&pool)
        .await
        .unwrap();
    let before = schema(&pool).await;

    // the revision Python left it at, then the newest
    upgrade_to(&db, "0011", Some("alpha")).await.unwrap();
    assert_eq!(schema(&pool).await, before);
    migrate(&db, Some("alpha")).await.unwrap();
    let (start, duration): (String, f64) =
        sqlx::query_as("SELECT start_utc, total_duration FROM booking WHERE id = 'b1'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let time = db::time::from_sqlite(&start).unwrap();
    assert_eq!(db::time::to_sqlite(time), start);
    assert_eq!(start, "2030-01-02 03:04:05.123000");
    assert_eq!(duration, 3600.0);
}
