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

//! One API serving several devices, each under its path, with resources of its own

use chrono::Utc;
use qrace_runner::http::Api;
use qrace_runner::libs::config::{Devices, SettingsContext};
use qrace_runner::libs::db::Db;
use qrace_runner::services::devices::switch;
use qrace_runner::services::jobs::{Job, JobStatus, JobsStore, Stage};
use serde_json::json;

use crate::utils::cloud::{MockCloud, fixture};
use crate::utils::runner::*;

const NAMES: [&str; 2] = ["Alpha", "Beta"];

/// An API of the devices Alpha and Beta, Alpha the default, each with a database of its
/// own unless one is shared, and each with the settings the function gives it
async fn two_devices(
    shared_database: bool,
    extra: impl Fn(&str) -> Vec<(&'static str, String)>,
) -> TestApi {
    let folder = tempfile::tempdir().expect("a folder");
    let cloud = MockCloud::start().await;
    let env_files: Vec<_> = NAMES
        .iter()
        .map(|name| {
            let own = folder.path().join(name);
            std::fs::create_dir(&own).expect("a folder");
            let database = if shared_database {
                folder.path().join("shared.db")
            } else {
                own.join(format!("{name}.db"))
            };
            let mut values = extra(name);
            values.push((
                "BOOKING_DB_URL",
                format!("sqlite:///{}", database.display()),
            ));
            let values: Vec<(&str, &str)> = values
                .iter()
                .map(|(key, value)| (*key, value.as_str()))
                .collect();
            let device = (*name, "runner_config.toml", "dummy_system.seed.toml");
            settings(&own, device, &cloud.url, &values);
            own.join(format!("{name}.env"))
        })
        .collect();
    let context = SettingsContext {
        environment: Default::default(),
        current_dir: folder.path().to_owned(),
        app_root: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")),
    };
    let devices = Devices::load(&env_files, &context).expect("the settings");
    let api = Api::start(&devices).await.expect("an API");
    let db = Db::connect(&devices.default_device().booking_db_url)
        .await
        .expect("a database");
    TestApi {
        router: api.router(),
        cloud,
        devices,
        db,
        device: NAMES[0].to_owned(),
        folder,
    }
}

#[tokio::test]
async fn each_device_path_reaches_that_device() {
    let api = two_devices(false, |name| {
        let count = if name == "Beta" { "7" } else { "2" };
        vec![("MAX_SLOTS_PER_DAY", count.to_owned())]
    })
    .await;

    let mut limits = Vec::new();
    for path in ["/Beta", "/Alpha", ""] {
        let config = api.get(&format!("{path}/bookings/config"), "").await;
        limits.push(config.json()["max_slots_per_day"].clone());
    }

    assert_eq!(limits, [json!(7), json!(2), json!(2)]);
}

#[tokio::test]
async fn switching_a_device_off_leaves_the_others_on() {
    let api = two_devices(true, |_| Vec::new()).await;
    let response = api.admin("POST", "/Alpha/switch/off").await;
    assert_eq!(response.status, 200, "{}", response.json());

    let alpha = switch::is_off(&api.db, "Alpha").await.unwrap();
    let beta = switch::is_off(&api.db, "Beta").await.unwrap();

    assert_eq!((alpha, beta), (true, false));
}

#[tokio::test]
async fn a_booking_on_one_device_leaves_the_others_free() {
    let api = two_devices(true, |_| Vec::new()).await;
    let start = Utc::now() + seconds(3600.0);
    let body = json!({
        "start_utc": start.to_rfc3339(),
        "end_utc": (start + seconds(600.0)).to_rfc3339(),
    });
    let user = cloud_user(&uuid4());

    let alpha = api.json("/Alpha/bookings", &user, &body).await;
    let beta = api.json("/Beta/bookings", &user, &body).await;
    let listed = api.get("/Beta/bookings", &uuid4()).await;

    assert_eq!(
        (alpha.status, beta.status),
        (200.try_into().unwrap(), 200.try_into().unwrap())
    );
    let ids: Vec<_> = listed.json()["data"]
        .as_array()
        .expect("bookings")
        .iter()
        .map(|booking| booking["id"].clone())
        .collect();
    assert_eq!(ids, [beta.json()["id"].clone()]);
}

/// Alpha checks the cloud's signatures with another key than the cloud signs with, so only a request
/// that reaches Beta is let in
#[tokio::test]
async fn each_route_group_reaches_the_device_its_path_names() {
    let api = two_devices(false, |name| {
        let key = if name == "Alpha" {
            "public-runner-key.pem"
        } else {
            "cloud_public_key.pem"
        };
        vec![("CLOUD_PUBLIC_KEY_PATH", fixture(key).display().to_string())]
    })
    .await;

    for path in [
        "/static-properties",
        "/bookings",
        "/jobs",
        "/recalibration/runs",
    ] {
        let alpha = api.admin("GET", &format!("/Alpha{path}")).await;
        let beta = api.admin("GET", &format!("/Beta{path}")).await;

        assert_eq!(alpha.status, 401, "{path}: {}", alpha.json());
        assert_ne!(beta.status, 401, "{path}: {}", beta.json());
    }
}

#[tokio::test]
async fn each_device_has_its_own_jobs() {
    let api = two_devices(true, |_| Vec::new()).await;
    let beta = JobsStore::new(api.db.clone(), "Beta");
    let job = Job {
        job_id: uuid4(),
        device: "Beta".to_owned(),
        calibration_date: String::new(),
        user_id: None,
        estimated_duration: None,
        timestamps: None,
        stage: Stage::PreProcQ,
        status: JobStatus::Pending,
        failure_reason: None,
        cancellation_reason: None,
        download_url: None,
        result: None,
        sealed_result: None,
        sealed_reason: None,
        created_at: None,
        updated_at: None,
    };
    beta.insert(&job, false).await.expect("a row");

    let path = |device: &str| format!("/{device}/jobs/{}", job.job_id);
    let alpha = api.admin("GET", &path("Alpha")).await;
    let beta = api.admin("GET", &path("Beta")).await;

    assert_eq!(alpha.status, 404, "{}", alpha.json());
    assert_eq!(beta.status, 200, "{}", beta.json());
}
