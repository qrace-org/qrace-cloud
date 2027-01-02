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

//! The jobs store, which the API and every worker write at once

use std::time::Duration;

use chrono::Utc;
use qrace_runner::libs::db::{Db, migrate};
use qrace_runner::services::jobs::{Job, JobError, JobStatus, JobsStore, Stage};

const DEVICE: &str = "alpha";
const TTL: Duration = Duration::from_secs(3600);

/// An empty store of one device, in a database of its own
async fn store(folder: &std::path::Path) -> (JobsStore, sqlx::SqlitePool) {
    let file = folder.join("jobs.db");
    let db = Db::connect(&format!("sqlite:///{}", file.display()))
        .await
        .unwrap();
    migrate(&db, None).await.unwrap();
    let pool = sqlx::SqlitePool::connect(&format!("sqlite://{}", file.display()))
        .await
        .unwrap();
    (JobsStore::new(db, DEVICE), pool)
}

/// A job of the device, waiting to be registered
fn job() -> Job {
    Job {
        job_id: "7c9e6679-7425-40de-944b-e07fc1f90ae7".to_owned(),
        device: DEVICE.to_owned(),
        calibration_date: String::new(),
        user_id: None,
        estimated_duration: None,
        timestamps: None,
        stage: Stage::RegQ,
        status: JobStatus::Pending,
        failure_reason: None,
        cancellation_reason: None,
        download_url: None,
        result: None,
        sealed_result: None,
        sealed_reason: None,
        created_at: Some(Utc::now().to_rfc3339()),
        updated_at: Some(Utc::now().to_rfc3339()),
    }
}

/// A worker moves a job's stage from what it read before; a cancel may come in between
#[tokio::test]
async fn a_job_that_ended_keeps_its_status_through_a_stage_update() {
    let folder = tempfile::tempdir().unwrap();
    let (store, _) = store(folder.path()).await;
    let job = job();
    store.insert(&job, false).await.unwrap();
    store
        .update(&job.job_id, |job| job.status = JobStatus::Cancelled)
        .await
        .unwrap();

    store
        .update(&job.job_id, |job| {
            job.status = JobStatus::Executing;
            job.stage = Stage::ExecW;
        })
        .await
        .unwrap();

    let stored = store.get_one(&job.job_id).await.unwrap();
    assert_eq!(
        (stored.status, stored.stage),
        (JobStatus::Cancelled, Stage::ExecW)
    );
}

/// Two API workers may each take an upload of a job before either has stored it
#[tokio::test]
async fn a_job_inserted_again_is_refused_and_left_as_it_was() {
    let folder = tempfile::tempdir().unwrap();
    let (store, _) = store(folder.path()).await;
    let job = job();
    store.insert(&job, false).await.unwrap();
    store
        .update(&job.job_id, |job| job.stage = Stage::ExecQ)
        .await
        .unwrap();

    let error = store.insert(&job, false).await.unwrap_err();

    assert!(matches!(error, JobError::Exists(_)), "{error}");
    let stored = store.get_one(&job.job_id).await.unwrap();
    assert_eq!(stored.stage, Stage::ExecQ);
}

/// An erasure must not keep the user's jobs longer than they would have been kept
#[tokio::test]
async fn clearing_a_user_from_their_jobs_leaves_when_the_jobs_expire() {
    let folder = tempfile::tempdir().unwrap();
    let (store, pool) = store(folder.path()).await;
    let job = Job {
        user_id: Some("erased-user".to_owned()),
        status: JobStatus::Successful,
        ..job()
    };
    store.insert(&job, false).await.unwrap();
    // written just over the time jobs are kept ago
    sqlx::query("UPDATE job SET updated_at = datetime('now', '-3660 seconds')")
        .execute(&pool)
        .await
        .unwrap();

    store.clear_user("erased-user").await.unwrap();
    let deleted = store.delete_expired(TTL).await.unwrap();

    let ids: Vec<_> = deleted.into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, [job.job_id]);
}
