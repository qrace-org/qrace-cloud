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

//! The settings of the devices a process serves

mod common;

use std::path::{Path, PathBuf};

use common::{context, test_environment};
use qrace_backend_config::{ConfigError, Devices, Environment};

/// Serves a device of each name, each with its own booking database and the given values in
/// its env file
fn load_test_devices(
    folder: &Path,
    names: &[&str],
    file_values: &[(&str, &str)],
    variables: &[(&str, &str)],
) -> Result<Devices, ConfigError> {
    let mut environment: Environment = test_environment(folder);
    environment.remove("QRACE_BACKEND_DEFAULT_PREFIX");
    environment.remove("QRACE_BACKEND_BOOKING_DB_URL");
    for (key, value) in variables {
        if value.is_empty() {
            environment.remove(*key);
        } else {
            environment.insert((*key).to_owned(), (*value).to_owned());
        }
    }
    let env_files: Vec<PathBuf> = names
        .iter()
        .map(|name| {
            let mut lines = format!(
                "QRACE_BACKEND_DEFAULT_PREFIX={name}\nQRACE_BACKEND_BOOKING_DB_URL=sqlite:///{}/{name}.db\n",
                folder.display()
            );
            for (key, value) in file_values {
                lines.push_str(&format!("{key}={value}\n"));
            }
            let file = folder.join(format!("{name}.env"));
            std::fs::write(&file, lines).unwrap();
            file
        })
        .collect();
    Devices::load(&env_files, &context(folder, environment))
}

#[test]
fn load_devices_serves_each_device_settings() {
    let folder = tempfile::tempdir().unwrap();

    let devices = load_test_devices(folder.path(), &["Alpha", "Beta"], &[], &[]).unwrap();

    assert_eq!(devices.names(), ["Alpha", "Beta"]);
    assert_eq!(devices.get(None).unwrap().default_prefix, "Alpha");
    let beta = devices.get(Some("Beta")).unwrap();
    assert_eq!(beta.default_prefix, "Beta");
    assert_eq!(
        beta.booking_db_url,
        format!("sqlite:///{}/Beta.db", folder.path().display())
    );
}

#[test]
fn qrace_backend_env_file_names_each_device_an_api_worker_serves() {
    let folder = tempfile::tempdir().unwrap();
    let mut environment = test_environment(folder.path());
    environment.remove("QRACE_BACKEND_DEFAULT_PREFIX");
    let env_files: Vec<String> = ["Alpha", "Beta"]
        .iter()
        .map(|name| {
            let file = folder.path().join(format!("{name}.env"));
            std::fs::write(&file, format!("QRACE_BACKEND_DEFAULT_PREFIX={name}\n")).unwrap();
            file.display().to_string()
        })
        .collect();
    environment.insert("QRACE_BACKEND_ENV_FILE".to_owned(), env_files.join(":"));

    let devices = Devices::load_from_environment(&context(folder.path(), environment)).unwrap();

    assert_eq!(devices.names(), ["Alpha", "Beta"]);
}

#[test]
fn device_env_variables_override_the_shared_ones() {
    let folder = tempfile::tempdir().unwrap();

    let devices = load_test_devices(
        folder.path(),
        &["sim", "sim_2q"],
        &[],
        &[
            ("QRACE_BACKEND_MAX_IDLE_TIME", "7"),
            ("QRACE_BACKEND_SIM_2Q_MAX_IDLE_TIME", "42"),
            ("QRACE_BACKEND_MAX_SLOTS_PER_DAY", ""),
            ("MAX_SLOTS_PER_DAY", "3"),
        ],
    )
    .unwrap();

    assert_eq!(devices.get(Some("sim")).unwrap().max_idle_time, 7);
    assert_eq!(devices.get(Some("sim_2q")).unwrap().max_idle_time, 42);
    // the default, as MAX_SLOTS_PER_DAY is not QRACE_BACKEND_ prefixed
    assert_eq!(devices.get(Some("sim_2q")).unwrap().max_slots_per_day, 1);
}

#[test]
fn env_file_keys_are_backend_prefixed() {
    let folder = tempfile::tempdir().unwrap();
    let no_port = [("QRACE_BACKEND_PORT", "")];

    let devices = load_test_devices(
        folder.path(),
        &["sim"],
        &[("QRACE_BACKEND_PORT", "8123")],
        &no_port,
    )
    .unwrap();
    assert_eq!(devices.get(Some("sim")).unwrap().port, 8123);

    let error =
        load_test_devices(folder.path(), &["sim"], &[("PORT", "8123")], &no_port).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("PORT must be written QRACE_BACKEND_<NAME>")
    );
}

#[test]
fn settings_of_other_programs_are_left_alone() {
    let folder = tempfile::tempdir().unwrap();
    let file_values = [
        ("QRACE_BACKEND_NAME_OF_ANOTHER_PROGRAM", "x"),
        ("QRACE_BACKEND_REDIS_PORT", "6379"),
    ];

    let devices = load_test_devices(folder.path(), &["sim"], &file_values, &[]).unwrap();

    assert_eq!(devices.get(Some("sim")).unwrap().default_prefix, "sim");
}

#[test]
fn each_device_has_its_own_executor_lock() {
    let folder = tempfile::tempdir().unwrap();

    let devices = load_test_devices(folder.path(), &["Alpha", "Beta"], &[], &[]).unwrap();

    // the lock is in the device's executor data folder
    assert_ne!(
        devices.get(Some("Alpha")).unwrap().executor_data_dir(),
        devices.get(Some("Beta")).unwrap().executor_data_dir()
    );
}
