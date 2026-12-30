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

//! What a cloud relies on, on either kind of database.

use qrace_cloud::libs::db::{Db, DbError};

use crate::utils::database::TestDatabase;

const INSERT: &str = "INSERT INTO audit (id, happened_at, actor, action, subject) VALUES ($1, 1, 'cloud', 'start', 'test')";

async fn count(db: &Db) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM audit")
        .fetch_one(db.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn what_was_written_is_there_after_connecting_again() {
    let database = TestDatabase::create().await;
    let db = Db::connect(&database.url).await.unwrap();
    sqlx::query(INSERT)
        .bind("1")
        .execute(db.pool())
        .await
        .unwrap();
    db.close().await;

    let again = Db::connect(&database.url).await.unwrap();

    assert_eq!(count(&again).await, 1);
}

#[tokio::test]
async fn a_transaction_that_is_not_committed_leaves_nothing() {
    let database = TestDatabase::create().await;
    let db = Db::connect(&database.url).await.unwrap();
    let mut transaction = db.begin().await.unwrap();
    sqlx::query(INSERT)
        .bind("1")
        .execute(&mut *transaction)
        .await
        .unwrap();
    drop(transaction);

    assert_eq!(count(&db).await, 0);
}

#[tokio::test]
async fn transactions_that_read_and_then_write_wait_for_each_other() {
    let database = TestDatabase::create().await;
    let db = Db::connect(&database.url).await.unwrap();
    let writers = (0..8).map(|number| {
        let db = db.clone();
        tokio::spawn(async move {
            let mut transaction = db.begin().await.unwrap();
            let _: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit")
                .fetch_one(&mut *transaction)
                .await
                .unwrap();
            sqlx::query(INSERT)
                .bind(number.to_string())
                .execute(&mut *transaction)
                .await
                .unwrap();
            transaction.commit().await.unwrap();
        })
    });
    // All are started before the first is waited for.
    for writer in writers.collect::<Vec<_>>() {
        writer.await.unwrap();
    }

    assert_eq!(count(&db).await, 8);
}

#[tokio::test]
async fn another_kind_of_database_is_refused_without_showing_the_password() {
    let error = Db::connect("mongodb://user:secret@host/name")
        .await
        .unwrap_err();

    assert!(matches!(error, DbError::UnsupportedUrl(_)));
    assert!(
        error.to_string().contains("mongodb://…@host/name"),
        "{error}"
    );
    assert!(!error.to_string().contains("secret"));
}
