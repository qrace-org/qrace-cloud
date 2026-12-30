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

//! The nonces of signed requests in the database

use std::time::Duration;

use qrace_runner::libs::db::{Db, migrate};
use qrace_runner::services::access::nonces;

/// A migrated database in the folder
async fn database(folder: &tempfile::TempDir) -> Db {
    let db = Db::connect(&format!(
        "sqlite:///{}/qrace-runner.db",
        folder.path().display()
    ))
    .await
    .unwrap();
    migrate(&db, None).await.unwrap();
    db
}

#[tokio::test]
async fn a_nonce_is_claimed_once() {
    let folder = tempfile::tempdir().unwrap();
    let db = database(&folder).await;
    let ttl = Duration::from_secs(60);

    let claims = [
        nonces::claim(&db, "device", "nonce", ttl).await.unwrap(),
        nonces::claim(&db, "device", "nonce", ttl).await.unwrap(),
    ];

    assert_eq!(claims, [true, false]);
}

#[tokio::test]
async fn an_expired_nonce_is_swept_and_can_be_claimed_again() {
    let folder = tempfile::tempdir().unwrap();
    let db = database(&folder).await;
    let long = Duration::from_secs(60);
    nonces::claim(&db, "device", "expired", Duration::from_millis(1))
        .await
        .unwrap();
    nonces::claim(&db, "device", "current", long).await.unwrap();
    tokio::time::sleep(Duration::from_millis(10)).await;

    nonces::delete_expired(&db).await.unwrap();
    let claims = [
        nonces::claim(&db, "device", "expired", long).await.unwrap(),
        nonces::claim(&db, "device", "current", long).await.unwrap(),
    ];

    assert_eq!(claims, [true, false]);
}

#[tokio::test]
async fn a_nonce_of_another_device_is_its_own() {
    let folder = tempfile::tempdir().unwrap();
    let db = database(&folder).await;
    let ttl = Duration::from_secs(60);

    let claims = [
        nonces::claim(&db, "device-a", "nonce", ttl).await.unwrap(),
        nonces::claim(&db, "device-b", "nonce", ttl).await.unwrap(),
    ];

    assert_eq!(claims, [true, true]);
}
