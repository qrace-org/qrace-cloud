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

//! The events kept for the cloud until it can be reached, and the claims on the cloud's nonces

use std::time::Duration;

use qrace_runner::libs::cloud::{
    DeviceEvent, EventData, SwitchData, kept, send_event, send_kept_events,
};
use qrace_runner::libs::db::{Db, migrate};

use crate::utils::cloud::MockCloud;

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

/// An event of the device being switched on
fn switched_on() -> DeviceEvent {
    DeviceEvent::new(EventData::SwitchedOn(SwitchData {
        date: chrono::Utc::now(),
    }))
}

#[tokio::test]
async fn an_event_cloud_cannot_take_is_kept_until_it_can() {
    let folder = tempfile::tempdir().unwrap();
    let db = database(&folder).await;
    let cloud = MockCloud::start().await;
    let client = cloud.client("private-runner-key.pem");
    let event = switched_on();

    cloud.set_unreachable(true).await;
    send_event(&db, Some(&client), &event).await.unwrap();
    let is_reached_while_down = send_kept_events(&db, &client, None).await.unwrap();
    cloud.set_unreachable(false).await;
    let is_reached = send_kept_events(&db, &client, None).await.unwrap();

    assert_eq!((is_reached_while_down, is_reached), (false, true));
    assert_eq!(cloud.sent_ids(), [event.id]);
    assert!(!kept::is_any_kept(&db, "loke").await.unwrap());
}

#[tokio::test]
async fn an_event_waits_behind_the_kept_ones() {
    let folder = tempfile::tempdir().unwrap();
    let db = database(&folder).await;
    let cloud = MockCloud::start().await;
    let client = cloud.client("private-runner-key.pem");
    let events = [switched_on(), switched_on(), switched_on()];

    cloud.set_unreachable(true).await;
    send_event(&db, Some(&client), &events[0]).await.unwrap();
    cloud.set_unreachable(false).await;
    send_event(&db, Some(&client), &events[1]).await.unwrap();
    send_event(&db, Some(&client), &events[2]).await.unwrap();

    assert!(cloud.sent_ids().is_empty());
    send_kept_events(&db, &client, None).await.unwrap();
    assert_eq!(cloud.sent_ids(), events.map(|event| event.id));
}

#[tokio::test]
async fn an_event_cloud_refuses_is_dropped() {
    let folder = tempfile::tempdir().unwrap();
    let db = database(&folder).await;
    let cloud = MockCloud::start().await;
    cloud.state.lock().unwrap().rejected_event_names = vec!["switched_on".to_owned()];

    send_event(
        &db,
        Some(&cloud.client("private-runner-key.pem")),
        &switched_on(),
    )
    .await
    .unwrap();

    assert!(!kept::is_any_kept(&db, "loke").await.unwrap());
}

#[tokio::test]
async fn a_kept_event_another_sender_claimed_is_left_to_it_until_its_claim_lapses() {
    let folder = tempfile::tempdir().unwrap();
    let db = database(&folder).await;
    let cloud = MockCloud::start().await;
    let client = cloud.client("private-runner-key.pem");
    let event = switched_on();
    cloud.set_unreachable(true).await;
    send_event(&db, Some(&client), &event).await.unwrap();
    cloud.set_unreachable(false).await;
    kept::claim_oldest(&db, "loke", Duration::from_secs(2))
        .await
        .unwrap()
        .unwrap();

    send_kept_events(&db, &client, None).await.unwrap();
    let sent_while_claimed = cloud.sent_ids();
    // past twice the client's response timeout
    tokio::time::sleep(Duration::from_millis(2100)).await;
    send_kept_events(&db, &client, None).await.unwrap();

    assert!(sent_while_claimed.is_empty());
    assert_eq!(cloud.sent_ids(), [event.id]);
}
