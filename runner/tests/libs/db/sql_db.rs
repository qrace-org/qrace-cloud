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

//! How the database is opened and locked. `TEST_BOOKING_DB_URL` names another database to run on

use std::time::Duration;

use qrace_runner::libs::db::{Db, FileLock};

use crate::utils::database::{connect, url};

#[tokio::test]
async fn a_sqlite_file_is_written_ahead_and_synced_at_checkpoints() {
    let folder = tempfile::tempdir().unwrap();
    let (_, pool) = connect(&url(folder.path(), "qrace-runner.db")).await;

    let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&pool)
        .await
        .unwrap();
    let synchronous: i64 = sqlx::query_scalar("PRAGMA synchronous")
        .fetch_one(&pool)
        .await
        .unwrap();
    let foreign_keys: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(&pool)
        .await
        .unwrap();

    // 1 is NORMAL
    assert_eq!(
        (journal_mode.as_str(), synchronous, foreign_keys),
        ("wal", 1, 0)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_immediate_session_waits_for_another_to_end() {
    let folder = tempfile::tempdir().unwrap();
    let url =
        std::env::var("TEST_BOOKING_DB_URL").unwrap_or_else(|_| url(folder.path(), "booking.db"));
    let db = Db::connect(&url).await.unwrap();

    let first = db.begin_immediate().await.unwrap();
    let other = db.clone();
    let second = tokio::spawn(async move { other.begin_immediate().await?.commit().await });
    tokio::time::sleep(Duration::from_secs(1)).await;
    let is_second_done_meanwhile = second.is_finished();
    first.commit().await.unwrap();
    second.await.unwrap().unwrap();

    assert!(!is_second_done_meanwhile);
}

#[test]
fn a_file_lock_is_one_holders_at_a_time() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(".start-up.lock");
    let held = FileLock::acquire(&path).unwrap();
    let waiter = std::thread::spawn({
        let path = path.clone();
        move || FileLock::acquire(&path).map(drop)
    });
    std::thread::sleep(Duration::from_millis(200));
    assert!(!waiter.is_finished());

    drop(held);
    waiter.join().unwrap().unwrap();

    assert!(path.exists());
}
