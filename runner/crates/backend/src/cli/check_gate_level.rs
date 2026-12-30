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

//! `qrace-backend check-gate-level`: whether each device's configs can run gate-level jobs, without its
//! instruments

use std::path::PathBuf;
use std::process::ExitCode;

use qrace_backend_circuits::gate_level;
use qrace_backend_config::{SettingsContext, read_device_settings};

/// Checks the devices of the env files, printing what it found of each; fails if it found an
/// error
pub fn run(env_files: &[PathBuf]) -> Result<ExitCode, String> {
    let context = SettingsContext::from_process().map_err(|error| error.to_string())?;
    let mut status = ExitCode::SUCCESS;
    for env_file in env_files {
        let resolved = gate_level::resolve(env_file, &context.current_dir);
        let settings =
            read_device_settings(&resolved, &context).map_err(|error| error.to_string())?;
        let findings = gate_level::check_device(&settings).map_err(|error| error.to_string())?;
        let (report, has_errors) = gate_level::report(env_file, &findings);
        print!("{report}");
        if has_errors {
            status = ExitCode::FAILURE;
        }
    }
    Ok(status)
}
