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

//! The test environment and the fixtures it names

use std::path::{Path, PathBuf};

use qrace_runner::libs::config;
use qrace_runner::libs::config::{Environment, SettingsContext};

/// The repository's root, where the example configs are
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .to_path_buf()
        .canonicalize()
        .expect("the repository's root")
}

/// The path of a fixture file
pub fn fixture(name: &str) -> PathBuf {
    root().join("tests/fixtures").join(name)
}

/// The text of a fixture file
pub fn fixture_str(name: &str) -> String {
    fixture(name).display().to_string()
}

/// The env variables of the tests, with their data in `folder`
pub fn test_environment(folder: &Path) -> Environment {
    let path = |file: &str| root().join(file).display().to_string();
    let text = |value: &str| value.to_owned();
    [
        ("APP_SETTINGS", text("test")),
        ("DEFAULT_PREFIX", text("system_test")),
        ("STORAGE_ROOT", folder.join("storage").display().to_string()),
        ("CONFIG", fixture_str("runner_config.toml")),
        ("CALIBRATION_SEED", fixture_str("dummy_system.seed.toml")),
        (
            "HARDWARE_CONFIG_FILE",
            fixture_str("dummy-hardware-config.json"),
        ),
        ("INSTRUMENTS_FILE", fixture_str("dummy-instruments.yml")),
        (
            "CALIBRATION_NODE_CONFIG_FILE",
            path("examples/node_config.example.toml"),
        ),
        (
            "CALIBRATION_DEVICE_CONFIG_FILE",
            path("examples/calib_device_config.example.toml"),
        ),
        (
            "CALIBRATION_SPI_CONFIG_FILE",
            fixture_str("dummy_spi_config.calib.toml"),
        ),
        ("JOB_PRE_PROC_POOL_DIRNAME", text("job_pre_proc_pool")),
        ("STORAGE_PREFIX_DIRNAME", text("system_test")),
        ("EXECUTOR_DATA_DIRNAME", text("test_executor_data")),
        ("CLOUD_URL", text("http://localhost:8005")),
        ("MACHINE_ROOT_URL", text("http://localhost:8010")),
        ("PORT", text("8010")),
        ("MAX_TIME_SLOT_LENGTH", text("3600")),
        ("MIN_TIME_SLOT_LENGTH", text("2")),
        ("MAX_SLOTS_PER_DAY", text("2")),
        ("MAX_RECALIBRATION_QUEUE_TIME", text("4")),
        ("CLOUD_RESPONSE_TIMEOUT", text("10.0")),
        ("CLOUD_CONNECTION_TIMEOUT", text("2.0")),
        ("CLOUD_CONNECTION_MAX_ATTEMPTS", text("1")),
        ("CLOUD_MAX_RECONNECTION_DELAY", text("0.0")),
        ("DEFAULT_RECALIBRATION_INTERVAL", text("10.0")),
        ("MAX_IDLE_TIME", text("1")),
        (
            "BOOKING_DB_URL",
            format!("sqlite:///{}", folder.join("booking.db").display()),
        ),
        (
            "JWT_SECRET",
            text("78e79946910251b0db6237d5eb38ece76225cf613da22b79ff4fe76d534c14fc"),
        ),
        ("JWT_TTL", text("120")),
        ("CLOUD_PUBLIC_KEY_PATH", fixture_str("cloud_public_key.pem")),
        ("CLOUD_NONCE_TTL", text("200")),
        ("PRIVATE_KEY_FILE", fixture_str("private-runner-key.pem")),
        ("CORS_ORIGINS", text("testclient,localhost,127.0.0.1")),
        ("LOG_LEVEL", text("ERROR")),
    ]
    .into_iter()
    .map(|(name, value)| (format!("QRACE_RUNNER_{name}"), value))
    .collect()
}

/// Where settings are read from in the folder, with the env variables given
pub fn context(folder: &Path, environment: Environment) -> SettingsContext {
    SettingsContext {
        environment,
        current_dir: folder.to_path_buf(),
        app_root: root(),
    }
}

/// Reads a TOML fixture as JSON's values
pub fn load_toml(file: &Path) -> serde_json::Value {
    let text = std::fs::read_to_string(file).expect("a TOML file");
    let table: toml::Table = toml::from_str(&text).expect("valid TOML");
    serde_json::to_value(table).expect("JSON's values")
}

/// Writes JSON's values as the TOML file
pub fn save_toml(file: &Path, value: &serde_json::Value) {
    let table = value.as_object().expect("a table");
    std::fs::write(file, config::pytoml::dumps(table)).expect("a written file");
}
