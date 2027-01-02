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

//! The dispatcher: which job each worker claims, and what becomes of it

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use qrace_runner::cli::worker::{Dispatcher, load};
use qrace_runner::libs::circuits::CircuitPool;
use qrace_runner::libs::config::Devices;
use qrace_runner::libs::db::{Db, migrate};
use qrace_runner::libs::results::ResultsError;
use qrace_runner::libs::scheduler::Scheduler;
use qrace_runner::services::access;
use qrace_runner::services::devices::DeviceResources;
use qrace_runner::services::jobs;
use qrace_runner::services::jobs::{Job, JobStatus, Stage, queue};
use qrace_runner::services::recalibration;

use crate::utils::cloud::MockCloud;
use crate::utils::runner::*;

/// The settings of the device, in a folder whose database the folder's devices share
async fn device_in(
    folder: &std::path::Path,
    name: &str,
    cloud_url: &str,
    extra: &[(&str, &str)],
    pool: &CircuitPool,
) -> DeviceResources {
    let (_, runner, seed) = DEVICES[0];
    let devices: Devices = settings(folder, (name, runner, seed), cloud_url, extra);
    load(devices.default_device(), false, pool)
        .await
        .expect("the device's resources")
}

/// A dispatcher of the devices' postprocessing
fn light(devices: Vec<DeviceResources>, pool: CircuitPool) -> Dispatcher {
    let mut dispatcher = Dispatcher::new(devices, false, true, pool);
    dispatcher.should_wait_while_offline = false;
    dispatcher
}

/// A dispatcher of the devices' heavy work
fn heavy(devices: Vec<DeviceResources>, pool: CircuitPool) -> Dispatcher {
    let mut dispatcher = Dispatcher::new(devices, true, false, pool);
    dispatcher.should_wait_while_offline = false;
    dispatcher
}

/// A job of the device waiting to be postprocessed
async fn executed_job(device: &DeviceResources, folder: &std::path::Path) {
    let job = Job {
        job_id: uuid4(),
        device: device.name().to_owned(),
        calibration_date: String::new(),
        user_id: None,
        estimated_duration: None,
        timestamps: None,
        stage: Stage::PstProcQ,
        status: JobStatus::Pending,
        failure_reason: None,
        cancellation_reason: None,
        download_url: None,
        result: None,
        sealed_result: None,
        sealed_reason: None,
        created_at: Some(Utc::now().to_rfc3339()),
        updated_at: Some(Utc::now().to_rfc3339()),
    };
    jobs::store_of(device)
        .insert(&job, false)
        .await
        .expect("a job");
    let results = folder.join(format!("{}.npz", job.job_id));
    std::fs::write(&results, "").expect("a results file");
    let is_set = queue::set_executed(
        &device.db,
        device.name(),
        &job.job_id,
        Utc::now(),
        &results.display().to_string(),
    )
    .await
    .expect("an update");
    assert!(is_set);
}

#[tokio::test]
async fn a_light_worker_takes_its_devices_in_turn() {
    let folder = tempfile::tempdir().unwrap();
    let cloud = MockCloud::start().await;
    let pool = CircuitPool::new(1).unwrap();
    let postprocessed = Arc::new(Mutex::new(Vec::new()));
    let mut devices = Vec::new();
    for name in ["alpha", "beta"] {
        let mut device = device_in(folder.path(), name, &cloud.url, &[], &pool).await;
        let seen = postprocessed.clone();
        device.read_results = Arc::new(move |_| {
            seen.lock().unwrap().push(name);
            Err(ResultsError::Invalid("unread".to_owned()))
        });
        executed_job(&device, folder.path()).await;
        executed_job(&device, folder.path()).await;
        devices.push(device);
    }

    Scheduler::default()
        .run(&mut light(devices, pool), true, None)
        .await
        .unwrap();

    assert_eq!(
        *postprocessed.lock().unwrap(),
        ["alpha", "beta", "alpha", "beta"]
    );
}

#[tokio::test]
async fn a_worker_with_nothing_to_do_waits_the_shortest_of_its_devices_settings() {
    let folder = tempfile::tempdir().unwrap();
    let cloud = MockCloud::start().await;
    let pool = CircuitPool::new(1).unwrap();
    let mut devices = Vec::new();
    for (name, wait) in [("alpha", "2.5"), ("beta", "0.5")] {
        let extra = [("MAX_WORKER_WAIT_TIME", wait)];
        devices.push(device_in(folder.path(), name, &cloud.url, &extra, &pool).await);
    }

    let wait = light(devices, pool).wait_seconds().await.unwrap();

    assert_eq!(wait, 0.5);
}

#[tokio::test]
async fn a_pass_sweeps_the_devices_expired_cloud_nonces() {
    let folder = tempfile::tempdir().unwrap();
    let cloud = MockCloud::start().await;
    let pool = CircuitPool::new(1).unwrap();
    let device = device_in(folder.path(), "alpha", &cloud.url, &[], &pool).await;
    let db = device.db.clone();
    let claim = || access::nonces::claim(&db, "alpha", "nonce", Duration::from_millis(1));
    assert!(claim().await.unwrap());
    tokio::time::sleep(Duration::from_millis(10)).await;

    Scheduler::default()
        .run(&mut light(vec![device], pool), true, None)
        .await
        .unwrap();

    let pool = sqlite(folder.path()).await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM nonce")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

/// A connection to the test's database, for what the API cannot write
async fn sqlite(folder: &std::path::Path) -> sqlx::SqlitePool {
    let file = folder.join("booking.db");
    sqlx::SqlitePool::connect(&format!("sqlite://{}", file.display()))
        .await
        .expect("a database")
}

/// Whether each connection the cloud was sent is still open
fn open_connections(cloud: &MockCloud) -> Vec<bool> {
    let state = cloud.state.lock().unwrap();
    state.connections.iter().map(|c| c.is_open).collect()
}

/// The cloud counts a device online only while it has a connection, and an idle device has no
/// event that would reopen it
#[tokio::test]
async fn a_heavy_worker_reconnects_its_device_once_cloud_is_back() {
    let folder = tempfile::tempdir().unwrap();
    let cloud = MockCloud::start().await;
    let pool = CircuitPool::new(1).unwrap();
    let device = device_in(folder.path(), "alpha", &cloud.url, &[], &pool).await;
    let mut worker = heavy(vec![device], pool);
    let mut scheduler = Scheduler::default();

    scheduler.run(&mut worker, true, None).await.unwrap();
    cloud.set_unreachable(true).await;
    cloud.set_unreachable(false).await;
    scheduler.run(&mut worker, true, None).await.unwrap();

    assert_eq!(open_connections(&cloud), [false, true]);
}

#[tokio::test]
async fn a_light_worker_leaves_the_connection_to_the_heavy_worker() {
    let folder = tempfile::tempdir().unwrap();
    let cloud = MockCloud::start().await;
    let pool = CircuitPool::new(1).unwrap();
    let device = device_in(folder.path(), "alpha", &cloud.url, &[], &pool).await;

    Scheduler::default()
        .run(&mut light(vec![device], pool), true, None)
        .await
        .unwrap();

    assert!(open_connections(&cloud).is_empty());
}

#[tokio::test]
async fn a_heavy_worker_that_cannot_reach_cloud_waits_before_trying_again() {
    let folder = tempfile::tempdir().unwrap();
    let cloud = MockCloud::start().await;
    let pool = CircuitPool::new(1).unwrap();
    let extra = [("CLOUD_MAX_RECONNECTION_DELAY", "1")];
    let device = device_in(folder.path(), "alpha", &cloud.url, &extra, &pool).await;
    let mut worker = heavy(vec![device], pool);
    let mut scheduler = Scheduler::default();

    cloud.set_unreachable(true).await;
    scheduler.run(&mut worker, true, None).await.unwrap();
    cloud.set_unreachable(false).await;
    scheduler.run(&mut worker, true, None).await.unwrap();
    let within_the_delay = open_connections(&cloud).len();
    tokio::time::sleep(Duration::from_millis(1100)).await;
    scheduler.run(&mut worker, true, None).await.unwrap();

    assert_eq!((within_the_delay, open_connections(&cloud).len()), (0, 1));
}

/// Two would each repeat
#[tokio::test(flavor = "multi_thread")]
async fn concurrent_schedulings_leave_one_recalibration_scheduled() {
    let folder = tempfile::tempdir().unwrap();
    let url = format!("sqlite:///{}", folder.path().join("booking.db").display());
    let db = Db::connect(&url).await.unwrap();
    migrate(&db, None).await.unwrap();

    let schedulings: Vec<_> = (0..8)
        .map(|_| {
            let db = db.clone();
            tokio::spawn(async move {
                recalibration::schedule(&db, "alpha", &uuid4(), Utc::now(), Some(60.0))
                    .await
                    .unwrap();
            })
        })
        .collect();
    for scheduling in schedulings {
        scheduling.await.unwrap();
    }

    let pool = sqlite(folder.path()).await;
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM recalibration WHERE status = 'scheduled'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
}
