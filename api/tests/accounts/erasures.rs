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

use chrono::{TimeDelta, Utc};
use qrace_cloud::services::accounts::{AccountError, Erasures};

use crate::utils::accounts::Accounts;

#[tokio::test]
async fn a_device_is_not_asked_to_forget_someone_whom_the_cloud_still_knows() {
    let accounts = Accounts::create().await;
    let erasures = Erasures::new(accounts.db.clone());
    let ada = accounts.add_user("ada@example.com").await;

    let devices = ["loke".to_owned()];
    erasures.begin(&ada.id, &devices, None).await.unwrap();
    let begun = erasures.list_at_device("loke").await.unwrap();
    erasures.finish(&ada.id).await.unwrap();
    let finished = erasures.list_at_device("loke").await.unwrap();

    assert!(begun.is_empty(), "{begun:?}");
    assert_eq!(finished, [ada.id]);
}

#[tokio::test]
async fn a_device_that_was_deleted_is_not_waited_for() {
    let accounts = Accounts::create().await;
    let erasures = Erasures::new(accounts.db.clone());
    let ada = accounts.add_user("ada@example.com").await;
    sqlx::query("INSERT INTO devices (name, public_key, registered_at) VALUES ('loke', '', 0)")
        .execute(accounts.db.pool())
        .await
        .unwrap();
    let devices = ["loke".to_owned(), "deleted".to_owned()];
    erasures.begin(&ada.id, &devices, None).await.unwrap();
    erasures.finish(&ada.id).await.unwrap();

    erasures.leave_deleted_devices().await.unwrap();

    assert_eq!(erasures.list_at_device("loke").await.unwrap(), [ada.id]);
    let gone = erasures.list_at_device("deleted").await.unwrap();
    assert!(gone.is_empty(), "{gone:?}");
}

#[tokio::test]
async fn someone_who_comes_back_in_time_is_not_forgotten() {
    let accounts = Accounts::create().await;
    let erasures = Erasures::new(accounts.db.clone());
    let ada = accounts.add_user("ada@example.com").await;

    let before_she_came = Utc::now() - TimeDelta::days(1);
    let refused = erasures.begin(&ada.id, &[], Some(before_she_came)).await;

    assert!(
        matches!(refused, Err(AccountError::NotFound(_))),
        "{refused:?}"
    );
    assert!(accounts.users.get(&ada.id).await.unwrap().is_active);
    assert!(erasures.list_begun().await.unwrap().is_empty());
}
