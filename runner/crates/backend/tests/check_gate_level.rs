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

//! The `qrace-backend check-gate-level` command

#[path = "../../libs/config/tests/common/mod.rs"]
mod common;

use std::process::{Command, Output};

use common::{fixture_str, test_environment};

/// Runs the command on an empty env file, in the test environment with the variables set
fn check(variables: &[(&str, String)]) -> (Output, String) {
    let folder = tempfile::tempdir().expect("a folder");
    let env_file = folder.path().join("device.env");
    std::fs::write(&env_file, "").expect("an env file");
    let output = Command::new(env!("CARGO_BIN_EXE_qrace-backend"))
        .arg("check-gate-level")
        .arg(&env_file)
        .current_dir(folder.path())
        .env_clear()
        .envs(test_environment(folder.path()))
        .envs(variables.iter().cloned())
        .output()
        .expect("qrace-backend runs");
    (output, env_file.display().to_string())
}

#[test]
fn check_gate_level_prints_what_it_found_and_exits_1_on_an_error() {
    let (output, env_file) = check(&[]);

    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.starts_with(&format!("{env_file}: ")), "{text}");
    assert!(
        text.contains("  error   q13: the LO of q13:mw-q13.01 is 5306.0 MHz"),
        "{text}"
    );
}

/// Its chip plays behind dummy clusters, whose hardware config it has
#[test]
fn a_simulated_device_is_checked_as_one_on_clusters() {
    let (output, env_file) = check(&[
        (
            "QRACE_BACKEND_CONFIG",
            fixture_str("backend_config.simq2.toml"),
        ),
        (
            "QRACE_BACKEND_CALIBRATION_SEED",
            fixture_str("sim_2q.seed.toml"),
        ),
    ]);

    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains(&format!("{env_file}: 0 errors")), "{text}");
}
