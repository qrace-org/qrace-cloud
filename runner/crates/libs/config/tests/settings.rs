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

//! A device's settings, from its env file and the environment

mod common;

use std::path::Path;

use common::{context, fixture, fixture_str, test_environment};
use qrace_backend_config::device_parameters::BackendConfig;
use qrace_backend_config::hardware::load_hardware_config;
use qrace_backend_config::instruments::Instruments;
use qrace_backend_config::{Devices, Environment};

/// The test environment's settings with the variables set over it
fn read(
    folder: &Path,
    variables: &[(&str, &str)],
) -> Result<Devices, qrace_backend_config::ConfigError> {
    let mut environment: Environment = test_environment(folder);
    for (key, value) in variables {
        environment.insert((*key).to_owned(), (*value).to_owned());
    }
    Devices::load(&[], &context(folder, environment))
}

#[test]
fn load_instruments_and_hardware_config_files() {
    let instruments = Instruments::from_yaml(&fixture("generic-instruments.yml")).unwrap();
    let hardware = load_hardware_config(&fixture("generic-hardware-config.json")).unwrap();

    assert!(!instruments.0.is_empty());
    assert!(
        hardware
            .as_object()
            .is_some_and(|config| !config.is_empty())
    );
    assert!(
        hardware
            .pointer("/connectivity/graph")
            .is_none_or(|graph| graph.is_array())
    );
}

#[test]
fn load_hardware_config_of_quantify_schedulers_config_type() {
    let folder = tempfile::tempdir().unwrap();
    let text = std::fs::read_to_string(fixture("generic-hardware-config.json")).unwrap();
    let mut config: serde_json::Value = serde_json::from_str(&text).unwrap();
    config["config_type"] =
        "quantify_scheduler.backends.qblox_backend.QbloxHardwareCompilationConfig".into();
    let file = folder.path().join("hardware-config.json");
    std::fs::write(&file, config.to_string()).unwrap();

    let loaded = load_hardware_config(&file).unwrap();

    assert!(!loaded.as_object().unwrap().is_empty());
}

/// Reads a simulated device's settings with the seed, as starting it does
fn start_simulator_with_seed(seed: &str) -> String {
    let folder = tempfile::tempdir().unwrap();
    let devices = read(
        folder.path(),
        &[
            ("QRACE_BACKEND_DEFAULT_PREFIX", "sim_1q"),
            (
                "QRACE_BACKEND_CONFIG",
                &fixture_str("backend_config.simq1.toml"),
            ),
            ("QRACE_BACKEND_CALIBRATION_SEED", seed),
        ],
    )
    .unwrap();
    let device = devices.default_device();
    BackendConfig::from_toml(&device.config, &device.calibration_seed)
        .expect_err("a simulator without a calibration")
        .to_string()
}

#[test]
fn calibration_seed_required_for_simulator() {
    let message = start_simulator_with_seed(&fixture_str("non-existent.toml"));

    assert!(message.contains("Calibration config is required for simulators."));
}

#[test]
fn calibration_seed_broken_for_simulator() {
    let message = start_simulator_with_seed(&fixture_str("broken.seed.toml"));

    assert!(message.contains("Calibration config is required for simulators."));
}

#[test]
fn instruments_file_is_broken() {
    let error = Instruments::from_yaml(&fixture("broken-instruments.yml"));

    assert!(matches!(
        error,
        Err(qrace_backend_config::ConfigError::Invalid(_))
    ));
}

#[test]
fn max_worker_wait_time_must_be_above_zero() {
    let folder = tempfile::tempdir().unwrap();
    for wait in ["0", "-1"] {
        let error = read(
            folder.path(),
            &[("QRACE_BACKEND_MAX_WORKER_WAIT_TIME", wait)],
        )
        .unwrap_err();

        assert!(
            error.to_string().contains("max_worker_wait_time"),
            "{error}"
        );
    }
}

#[test]
fn relative_paths_are_read_from_the_folder_the_settings_are_read_in() {
    let folder = tempfile::tempdir().unwrap();
    let cwd = folder.path();

    let devices = read(
        cwd,
        &[
            ("QRACE_BACKEND_HARDWARE_CONFIG_FILE", "hardware-config.json"),
            ("QRACE_BACKEND_CALIBRATION_SEED", "./calibration.seed.toml"),
            ("QRACE_BACKEND_BOOKING_DB_URL", "sqlite:///booking_db.db"),
        ],
    )
    .unwrap();

    let device = devices.default_device();
    assert_eq!(
        device.hardware_config_file,
        cwd.join("hardware-config.json")
    );
    assert_eq!(device.calibration_seed, cwd.join("calibration.seed.toml"));
    assert_eq!(
        device.booking_db_url,
        format!("sqlite:///{}", cwd.join("booking_db.db").display())
    );
}

#[test]
fn absolute_and_memory_database_urls_stay_as_they_are() {
    let folder = tempfile::tempdir().unwrap();
    for url in [
        "sqlite:////var/lib/qrace-backend/booking_db.db",
        "sqlite:///:memory:",
        "sqlite://",
    ] {
        let devices = read(folder.path(), &[("QRACE_BACKEND_BOOKING_DB_URL", url)]).unwrap();

        assert_eq!(devices.default_device().booking_db_url, url);
    }
}
