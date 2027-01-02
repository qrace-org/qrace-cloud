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
//! The `provision` command, which has the script that the packages install do the work

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use clap::ValueEnum;
use tempfile::TempDir;

use super::args::ProvisionArgs;
use super::twin;
use crate::libs::config::{SettingsContext, read_device_settings};

/// The script, below the folder that the program's own is in, or one further up
const SCRIPT: &str = "share/qrace-runner/provision.sh";

/// Creates an instance. The script takes this process's place, except for a twin, whose files
/// are deleted after it
pub fn run(args: &ProvisionArgs) -> Result<ExitCode, String> {
    if args.instance.twin_of.is_some() {
        return make_instance(args).map(|()| ExitCode::SUCCESS);
    }
    let error = get_command(args)?.exec();
    Err(format!("cannot run {SCRIPT}: {error}"))
}

/// Creates an instance, and comes back once it is there
pub fn make_instance(args: &ProvisionArgs) -> Result<(), String> {
    let twin_files = args.instance.twin_of.as_deref();
    let twin_files = twin_files
        .map(|env_file| make_twin_files(&args.name, env_file))
        .transpose()?;
    let mut command = get_command(args)?;
    if let Some(folder) = &twin_files {
        command.arg("--files").arg(folder.path());
    }
    let status = command
        .status()
        .map_err(|error| format!("cannot run {SCRIPT}: {error}"))?;
    if !status.success() {
        return Err(format!("the instance '{}' was not made", args.name));
    }
    Ok(())
}

/// The configs of a twin of the device of the env file, in a folder that is deleted with what is
/// returned
fn make_twin_files(name: &str, env_file: &Path) -> Result<TempDir, String> {
    // without the file, the settings would be those of the environment, which may be another device's
    std::fs::File::open(env_file)
        .map_err(|error| format!("cannot read {}: {error}", env_file.display()))?;
    let context = SettingsContext::from_process().map_err(|error| error.to_string())?;
    let env_file = std::path::absolute(env_file).map_err(|error| error.to_string())?;
    let real = read_device_settings(&env_file, &context).map_err(|error| error.to_string())?;
    let folder = tempfile::tempdir().map_err(|error| error.to_string())?;
    twin::write_files(name, &real, folder.path())?;
    Ok(folder)
}

/// The script with the arguments that it needs
fn get_command(args: &ProvisionArgs) -> Result<Command, String> {
    let script = find_script().ok_or(
        "share/qrace-runner is missing: install a package, or run `pkg/share.sh target/debug/share/qrace-runner` in a checkout",
    )?;
    let mut command = Command::new(script);
    command.args(list_arguments(args));
    Ok(command)
}

fn find_script() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?.canonicalize().ok()?;
    program
        .ancestors()
        .skip(1)
        .map(|folder| folder.join(SCRIPT))
        .find(|script| script.is_file())
}

/// The arguments as the script takes them; it knows the defaults of those not given
fn list_arguments(args: &ProvisionArgs) -> Vec<String> {
    let device = args
        .instance
        .device
        .to_possible_value()
        .expect("no device is skipped");
    let mut arguments = vec![
        args.name.clone(),
        "--device".to_owned(),
        device.get_name().to_owned(),
    ];
    if let Some(port) = args.instance.port {
        arguments.extend(["--port".to_owned(), port.to_string()]);
    }
    if let Some(folder) = &args.instance.folder {
        arguments.extend(["--folder".to_owned(), folder.clone()]);
    }
    arguments
}
