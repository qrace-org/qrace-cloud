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

mod common;

use chrono::Utc;
use common::mss::{MockMss, fixture};
use common::*;
use qrace_backend::http::Api;
use qrace_backend_config::{Devices, SettingsContext};
use qrace_backend_db::Db;
use qrace_backend_jobs::{Job, JobStatus, JobsStore, Stage};
use serde_json::json;

const NAMES: [&str; 2] = ["Alpha", "Beta"];

/// An API of the devices Alpha and Beta, Alpha the default, each with a database of its
/// own unless one is shared, and each with the settings the function gives it
async fn two_devices(
    shared_database: bool,
    extra: impl Fn(&str) -> Vec<(&'static str, String)>,
) -> TestApi {
    let folder = tempfile::tempdir().expect("a folder");
    let mss = MockMss::start().await;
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
            let device = (*name, "backend_config.toml", "dummy_system.seed.toml");
            settings(&own, device, &mss.url, &values);
            own.join(format!("{name}.env"))
        })
        .collect();
    let context = SettingsContext {
        environment: Default::default(),
        current_dir: folder.path().to_owned(),
        app_root: std::path::PathBuf::from(env!("REPOSITORY_ROOT")),
    };
    let devices = Devices::load(&env_files, &context).expect("the settings");
    let api = Api::start(&devices).await.expect("an API");
    let db = Db::connect(&devices.default_device().booking_db_url)
        .await
        .expect("a database");
    TestApi {
        router: api.router(),
        mss,
        devices,
        db,
        device: NAMES[0].to_owned(),
        folder,
    }
}

/// The API of two devices, with their settings as they are
async fn plain() -> TestApi {
    two_devices(false, |_| Vec::new()).await
}

#[tokio::test]
async fn each_device_path_reaches_that_device() {
    let api = plain().await;
    let id = uuid4();
    let body = json!({"id": id, "name": "A", "email": "a@example.com"});
    let response = api.json("/Beta/users", &mss_admin(), &body).await;
    assert_eq!(response.status, 200, "{}", response.json());

    let ids = async |path: &str| {
        let response = api.admin("GET", path).await;
        response.json()["data"]
            .as_array()
            .expect("users")
            .iter()
            .map(|user| user["id"].clone())
            .collect::<Vec<_>>()
    };

    assert!(ids("/Beta/users").await.contains(&json!(id)));
    assert!(!ids("/Alpha/users").await.contains(&json!(id)));
    assert!(!ids("/users").await.contains(&json!(id)));
}

#[tokio::test]
async fn switching_a_device_off_leaves_the_others_on() {
    let api = plain().await;
    let response = api.admin("POST", "/Alpha/switch/off").await;
    assert_eq!(response.status, 200, "{}", response.json());

    let alpha = api.get("/Alpha/switch/status", &uuid4()).await;
    let beta = api.get("/Beta/switch/status", &uuid4()).await;

    assert_eq!(alpha.json(), json!({"status": "OFF"}));
    assert_eq!(beta.json(), json!({"status": "ON"}));
}

#[tokio::test]
async fn a_booking_on_one_device_leaves_the_others_free() {
    let api = two_devices(true, |_| Vec::new()).await;
    let start = Utc::now() + seconds(3600.0);
    let body = json!({
        "start_utc": start.to_rfc3339(),
        "end_utc": (start + seconds(600.0)).to_rfc3339(),
    });
    let user = mss_user(&uuid4());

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

/// Alpha checks MSS's signatures with another key than MSS signs with, so only a request
/// that reaches Beta is let in
#[tokio::test]
async fn each_route_group_reaches_the_device_its_path_names() {
    let api = two_devices(false, |name| {
        let key = if name == "Alpha" {
            "public-backend-key.pem"
        } else {
            "mss_public_key.pem"
        };
        vec![("MSS_PUBLIC_KEY_PATH", fixture(key).display().to_string())]
    })
    .await;

    for path in [
        "/",
        "/static-properties",
        "/users",
        "/bookings",
        "/jobs",
        "/recalibration/info",
        "/switch/status",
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
