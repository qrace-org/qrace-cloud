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

//! What a worker starts on: the migrated database, the settings and the device's resources

#[path = "../../runner/tests/common/mod.rs"]
mod common;

use common::{cloud, *};
use qrace_runner::cli::worker::load;
use qrace_runner_circuits::CircuitPool;

/// No test reaches the cloud here
const NO_CLOUD: &str = "http://127.0.0.1:1";

#[tokio::test]
async fn a_worker_migrates_the_database_it_starts_on() {
    let folder = tempfile::tempdir().unwrap();
    let devices = settings(folder.path(), DEVICES[0], NO_CLOUD, &[]);
    let pool = CircuitPool::new(1).unwrap();

    load(devices.default_device(), false, &pool).await.unwrap();

    let file = folder.path().join("booking.db");
    let database = sqlx::SqlitePool::connect(&format!("sqlite://{}", file.display()))
        .await
        .unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM sqlite_master WHERE name = 'job'")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

/// The heavy worker's executor build fails if the hardware config is broken
#[tokio::test]
async fn hardware_config_is_broken() {
    let folder = tempfile::tempdir().unwrap();
    let broken = cloud::fixture("broken-hardware-config.json")
        .display()
        .to_string();
    let extra = [("HARDWARE_CONFIG_FILE", broken.as_str())];
    let devices = settings(folder.path(), DEVICES[0], NO_CLOUD, &extra);
    let pool = CircuitPool::new(1).unwrap();

    let error = load(devices.default_device(), true, &pool).await.err();

    assert!(error.is_some());
}

/// As a worker of a device on clusters does after provisioning, its clusters dummies
#[tokio::test]
async fn a_worker_starts_on_the_examples_as_they_are() {
    let folder = tempfile::tempdir().unwrap();
    let root = std::path::PathBuf::from(env!("REPOSITORY_ROOT"));
    let example = |name: &str| root.join(name).display().to_string();
    let examples = [
        ("CONFIG", example("examples/runner_config.example.toml")),
        (
            "HARDWARE_CONFIG_FILE",
            example("examples/hardware-config.example.json"),
        ),
        (
            "INSTRUMENTS_FILE",
            example("examples/instruments.example.yml"),
        ),
        (
            "CALIBRATION_SPI_CONFIG_FILE",
            example("examples/spi_config.example.toml"),
        ),
    ];
    let seed = folder.path().join("calibration.seed.toml");
    std::fs::copy(root.join("examples/calibration.seed.example.toml"), &seed).unwrap();
    let seed = seed.display().to_string();
    let mut extra: Vec<(&str, &str)> = examples
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    extra.push(("CALIBRATION_SEED", &seed));
    let devices = settings(folder.path(), DEVICES[0], NO_CLOUD, &extra);
    let pool = CircuitPool::new(1).unwrap();

    load(devices.default_device(), true, &pool).await.unwrap();
}
