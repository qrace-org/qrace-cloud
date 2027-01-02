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

//! The jobs of a database, as time goes by.

use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

use chrono::TimeDelta;
use qrace_cloud::libs::db::Db;
use qrace_cloud::services::accounts::{Member, OpenProject, ProjectKeys, Projects};
use qrace_cloud::services::devices::{Asker, CloudKey, Links};
use qrace_cloud::services::jobs::{
    Courier, Data, Delivery, Job, JobError, JobFiles, JobShape, JobStatus, JobUpdate, Jobs, NewJob,
};

use crate::utils::database::TestDatabase;

/// A day less than nothing, so that what was done just now is long ago.
const PASSED: TimeDelta = TimeDelta::days(-1);
const DAY: TimeDelta = TimeDelta::days(1);

/// The jobs of a database with a user and a project of hers, which is given opened.
async fn start() -> (TestDatabase, Jobs, OpenProject) {
    let database = TestDatabase::create().await;
    let db = Db::connect(&database.url).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, email, is_admin, is_active, pseudonym, is_in_statistics, created_at, last_active_at) \
         VALUES ('ada', 'ada@example.com', 0, 1, 'a', 1, 0, 0)",
    )
    .execute(db.pool())
    .await
    .unwrap();
    let project = Projects::new(db.clone()).create("p", "", "ada", 60.0).await;
    let member = Member {
        project_id: &project.unwrap().id,
        user_id: "ada",
        token_id: None,
        pair: None,
    };
    let project = ProjectKeys::new(db.clone()).open(member).await.unwrap();
    (database, Jobs::new(db), project)
}

async fn create(jobs: &Jobs, project: &OpenProject) -> Job {
    let new = NewJob {
        device: "loke",
        twin_of: None,
        runner: None,
        project,
        user_id: "ada",
        calibration_date: None,
        is_pulse_allowed: false,
        source: None,
    };
    jobs.create(&new, 10, i64::MAX).await.unwrap().0
}

#[tokio::test]
async fn nobody_else_on_the_machine_reads_the_files() {
    let folder = tempfile::tempdir().unwrap();
    let jobs = folder.path().join("cloud/jobs");

    JobFiles::open(&jobs, 1).await.unwrap();

    for made in [
        "cloud",
        "cloud/jobs",
        "cloud/jobs/circuits",
        "cloud/jobs/data",
    ] {
        let mode = folder
            .path()
            .join(made)
            .metadata()
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700, "{made}");
    }
}

#[tokio::test]
async fn a_job_that_has_ended_takes_no_circuits() {
    let (_database, jobs, project) = start().await;
    let folder = tempfile::tempdir().unwrap();
    let files = JobFiles::open(folder.path(), 1).await.unwrap();
    let key = CloudKey::read_or_make(&folder.path().join("key.pem")).unwrap();
    let courier = Courier::new(jobs.clone(), files, Arc::new(Links::new(key)));
    let job = create(&jobs, &project).await;
    jobs.end(&job.id, JobStatus::Cancelled, "no more")
        .await
        .unwrap();

    let refused = courier
        .accept(&job, b"{}", &JobShape::default(), None)
        .await;

    assert!(matches!(refused, Err(JobError::Conflict(_))), "{refused:?}");
}

#[tokio::test]
async fn the_jobs_of_a_deleted_device_fail_and_can_be_deleted() {
    let (_database, jobs, project) = start().await;
    let folder = tempfile::tempdir().unwrap();
    let files = JobFiles::open(folder.path(), 1).await.unwrap();
    let key = CloudKey::read_or_make(&folder.path().join("key.pem")).unwrap();
    let courier = Courier::new(jobs.clone(), files, Arc::new(Links::new(key)));
    let open = create(&jobs, &project).await;
    let done = create(&jobs, &project).await;
    for job in [&open, &done] {
        let is_changed = jobs.set_delivery(&job.id, Delivery::Awaited, Delivery::Delivered);
        assert!(is_changed.await.unwrap());
    }
    let status = JobStatus::Successful;
    jobs.end(&done.id, status, "").await.unwrap();
    jobs.set_data(&done.id, Data::Remote, 0).await.unwrap();

    jobs.leave_deleted_devices().await.unwrap();

    let open = jobs.get(&open.id).await.unwrap();
    let done = jobs.get(&done.id).await.unwrap();
    assert_eq!(open.status, JobStatus::Failed);
    assert_eq!(open.reason.as_deref(), Some("the device was deleted"));
    assert_eq!((done.status, done.data), (status, Data::Missing));
    for job in [open, done] {
        courier.delete(&job, &Asker::default()).await.unwrap();
    }
}

#[tokio::test]
async fn a_job_does_not_wait_for_its_circuits_for_ever() {
    let (_database, jobs, project) = start().await;
    let without_circuits = create(&jobs, &project).await;
    let sent = create(&jobs, &project).await;
    let is_changed = jobs.set_delivery(&sent.id, Delivery::Awaited, Delivery::Sent);
    assert!(is_changed.await.unwrap());

    let early = jobs.delete_awaited(DAY).await.unwrap();
    let late = jobs.delete_awaited(PASSED).await.unwrap();

    assert!(early.is_empty());
    assert_eq!(late, [without_circuits.id.as_str()]);
    let gone = jobs.get(&without_circuits.id).await;
    assert!(matches!(gone, Err(JobError::NotFound("job"))), "{gone:?}");
    let status = jobs.get(&sent.id).await.unwrap().status;
    assert_eq!(status, JobStatus::Pending);
}

#[tokio::test]
async fn a_job_that_may_have_reached_its_device_ends_and_still_costs_its_time() {
    let (_database, jobs, project) = start().await;
    let sent = create(&jobs, &project).await;
    let delivered = create(&jobs, &project).await;
    for (job, delivery) in [(&sent, Delivery::Sent), (&delivered, Delivery::Delivered)] {
        let is_changed = jobs.set_delivery(&job.id, Delivery::Awaited, delivery);
        assert!(is_changed.await.unwrap());
    }

    jobs.give_up_on_sent(DAY).await.unwrap();
    let early = jobs.get(&sent.id).await.unwrap();
    jobs.give_up_on_sent(PASSED).await.unwrap();
    let late = jobs.get(&sent.id).await.unwrap();
    let kept = jobs.get(&delivered.id).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let update = format!(
        r#"{{"job_id": "{}", "status": "successful", "actual_duration": 0.001}}"#,
        sent.id
    );
    let update = serde_json::from_str(&update).unwrap();
    jobs.apply("loke", &update).await.unwrap();
    let charged = jobs.get(&sent.id).await.unwrap();

    assert_eq!(early.status, JobStatus::Pending);
    assert_eq!(late.status, JobStatus::Failed);
    let reason = "whether the device got it is not known";
    assert_eq!(late.reason.as_deref(), Some(reason));
    assert_eq!(late.delivery, Delivery::Sent);
    assert_eq!(kept.status, JobStatus::Pending);
    assert_eq!(charged.status, JobStatus::Failed);
    assert_eq!(charged.qpu_seconds, Some(0.001));
}

#[tokio::test]
async fn a_job_changes_once_more_when_its_time_is_told_late() {
    let (_database, jobs, project) = start().await;
    let job = create(&jobs, &project).await;
    jobs.end(&job.id, JobStatus::Cancelled, "").await.unwrap();
    let cancelled = jobs.get(&job.id).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let update = format!(
        r#"{{"job_id": "{}", "status": "successful", "actual_duration": 0.001}}"#,
        job.id
    );

    let update = serde_json::from_str(&update).unwrap();
    jobs.apply("loke", &update).await.unwrap();

    let charged = jobs.get(&job.id).await.unwrap();
    assert_eq!(charged.status, JobStatus::Cancelled);
    assert!(charged.updated_at > cancelled.updated_at, "{charged:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_device_tells_at_once_costs_no_more_than_the_time_that_has_passed() {
    let (database, jobs, project) = start().await;
    let db = Db::connect(&database.url).await.unwrap();
    let mut updates = Vec::new();
    for _ in 0..5 {
        let id = create(&jobs, &project).await.id;
        let update =
            format!(r#"{{"job_id": "{id}", "status": "failed", "actual_duration": 1e300}}"#);
        updates.push(serde_json::from_str::<JobUpdate>(&update).unwrap());
    }
    for statement in [
        "INSERT INTO devices (name, public_key, registered_at) VALUES ('loke', '', 0)",
        "UPDATE jobs SET created_at = created_at - 100000",
    ] {
        sqlx::query(statement).execute(db.pool()).await.unwrap();
    }

    let told = updates.into_iter().map(|update| {
        let jobs = jobs.clone();
        async move {
            jobs.apply("loke", &update).await.unwrap();
            jobs.get(&update.job_id).await.unwrap().qpu_seconds.unwrap()
        }
    });
    let costs = told.collect::<tokio::task::JoinSet<_>>().join_all().await;

    let cost: f64 = costs.iter().sum();
    assert!((100.0..130.0).contains(&cost), "{cost}");
}
