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

//! The `qrace-runner` command

use std::path::PathBuf;
use std::process::ExitCode;

use qrace_runner::cli::{
    self, Command, check_gate_level, manual, provision, register, serve, start, worker,
};
use qrace_runner::libs::config::{Devices, SettingsContext};

/// Runs the command that the arguments name, and reports why it failed
fn main() -> ExitCode {
    let cli = match cli::parse(std::env::args_os().skip(1).collect()) {
        Ok(cli) => cli,
        Err(error) => error.exit(),
    };
    let outcome = match &cli.command {
        Command::CheckGateLevel(args) => check_gate_level::run(&args.env_files),
        Command::Provision(args) => provision::run(args),
        Command::Register(args) => register::run(args),
        Command::Completions { shell } => manual::print_completions(*shell),
        Command::Manual { folder } => manual::write_manual(folder),
        command => run_command(command).map(|()| ExitCode::SUCCESS),
    };
    match outcome {
        Ok(status) => status,
        Err(message) => {
            eprintln!("qrace-runner: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Loads the devices and runs the command on them, until it ends
fn run_command(command: &Command) -> Result<(), String> {
    let context = SettingsContext::from_process().map_err(|error| error.to_string())?;
    let devices = load_devices(command.env_files(), &context)?;
    check_worker_device(command, &devices)?;
    match command {
        Command::Serve(args) => serve::run(&devices, args),
        Command::Worker(args) => worker::run(&devices, args),
        Command::Start(args) => start::run(&devices, args),
        _ => unreachable!("run without devices"),
    }
}

/// The devices of the env files, or of the environment's if none are given
fn load_devices(env_files: &[PathBuf], context: &SettingsContext) -> Result<Devices, String> {
    let devices = if env_files.is_empty() {
        Devices::load_from_environment(context)
    } else {
        Devices::load(env_files, context)
    };
    devices.map_err(|error| error.to_string())
}

/// Refuses a worker of a device that is not among those loaded
fn check_worker_device(command: &Command, devices: &Devices) -> Result<(), String> {
    if let Command::Worker(args) = command
        && let Some(name) = args.device.as_deref()
        && devices.get(Some(name)).is_none()
    {
        return Err(format!(
            "no device named {name}; the devices are {}",
            devices.names().join(", ")
        ));
    }
    Ok(())
}
