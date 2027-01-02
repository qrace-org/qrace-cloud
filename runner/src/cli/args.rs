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

//! The arguments of the `qrace-runner` command

use std::ffi::OsString;
use std::num::ParseIntError;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{ArgAction, Args, CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

/// The names of the commands
const COMMANDS: [&str; 8] = [
    "start",
    "serve",
    "worker",
    "check-gate-level",
    "provision",
    "register",
    "completions",
    "manual",
];

/// Runs circuits on a quantum computer, or on a simulated one. `start` is the default command.
#[derive(Debug, Parser)]
#[command(
    name = "qrace-runner",
    disable_help_subcommand = true,
    infer_long_args = true,
    args_override_self = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// What `qrace-runner` is to do
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Serve the API, and run a heavy worker for each device and the light workers
    #[command(infer_long_args = true, args_override_self = true)]
    Start(StartArgs),
    /// Serve the API
    #[command(infer_long_args = true, args_override_self = true)]
    Serve(ServeArgs),
    /// Run one worker
    #[command(infer_long_args = true, args_override_self = true)]
    Worker(WorkerArgs),
    /// Check that devices' configs can run gate-level jobs, without their instruments
    CheckGateLevel(CheckArgs),
    /// Create an instance of the runner: its settings and its keys, and a service if you are root
    #[command(after_help = "Examples:
  qrace-runner provision sim1 --device sim_2q --folder .
  sudo qrace-runner provision lab1 --port 8011
  sudo qrace-runner provision lab1-twin --twin-of /etc/qrace-runner/lab1/runner.env --port 8012")]
    Provision(ProvisionArgs),
    /// Connect this computer to a cloud, as the runner of a device
    ///
    /// An administrator of the cloud gets the token with "New chip" or `qrace-cloud new-chip`. It works once, for 30 minutes.
    /// If there is no instance of the device's name here, one is created first, as by `provision`.
    #[command(after_help = "Examples:
  sudo qrace-runner register --url https://cloud.example.com --token qrace_reg_loke.x7Yq
  qrace-runner register --url http://localhost:8030 --token qrace_reg_sim1.k2Pz --device sim_2q --folder .")]
    Register(RegisterArgs),
    /// Print what lets a shell complete these commands as they are typed
    #[command(after_help = "Example:\n  source <(qrace-runner completions zsh)")]
    Completions {
        /// The shell they are for
        shell: Shell,
    },
    /// Write the pages of the manual to a folder, for an installer to put in place
    #[command(hide = true)]
    Manual {
        /// The folder, which must exist
        folder: PathBuf,
    },
}

/// The devices an instance can be created for
#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "snake_case")]
pub enum ProvisionedDevice {
    /// A device on Qblox clusters
    Cluster,
    /// A simulated transmon
    #[value(name = "sim_1q")]
    Sim1q,
    /// Two simulated transmons and their coupler
    #[value(name = "sim_2q")]
    Sim2q,
}

/// The arguments of `provision`
#[derive(Debug, Args)]
pub struct ProvisionArgs {
    /// The instance's name, by which a cloud knows it: letters, digits, _ and -.
    pub name: String,
    #[command(flatten)]
    pub instance: InstanceArgs,
}

/// The arguments of `register`
#[derive(Debug, Args)]
pub struct RegisterArgs {
    /// The address of the cloud, as in a browser.
    #[arg(long)]
    pub url: String,
    /// The token; default: it is asked for, which keeps it out of the shell's history.
    #[arg(long)]
    pub token: Option<String>,
    /// The fingerprint of the cloud's key, to refuse any other cloud.
    #[arg(long)]
    pub fingerprint: Option<String>,
    /// The settings of an instance that is there already, if they are in no folder of its name.
    #[arg(long, value_name = "ENV_FILE", conflicts_with_all = ["device", "twin_of", "port", "folder"])]
    pub env_file: Option<PathBuf>,
    #[command(flatten)]
    pub instance: InstanceArgs,
}

/// The instance that is created
#[derive(Debug, Clone, Args)]
pub struct InstanceArgs {
    /// The device it is for.
    #[arg(long, value_enum, default_value = "cluster")]
    pub device: ProvisionedDevice,
    /// Make a digital twin of the device of this instance: a simulated one with its configs, and
    /// with the chip that its calibration knows.
    #[arg(long, value_name = "ENV_FILE", conflicts_with = "device")]
    pub twin_of: Option<PathBuf>,
    /// The port its API listens on; default: 8010.
    #[arg(long)]
    pub port: Option<u16>,
    /// Make an instance of your own in this folder, with a key for you, and no service. Needs no
    /// root.
    #[arg(long)]
    pub folder: Option<String>,
}

/// The arguments of `check-gate-level`
#[derive(Debug, Args)]
pub struct CheckArgs {
    /// The env file of each device to check.
    #[arg(value_name = "ENV_FILES")]
    pub env_files: Vec<PathBuf>,
}

/// The env files of the devices
#[derive(Debug, Args)]
pub struct EnvFiles {
    /// The env file of a device to serve, given once for each device; default: the files
    /// QRACE_RUNNER_ENV_FILE names, separated as in PATH, or .env.
    #[arg(long = "env-file", value_name = "ENV_FILES", action = ArgAction::Append)]
    pub env_files: Vec<PathBuf>,
}

/// Where the API listens
#[derive(Debug, Args)]
pub struct ApiArgs {
    /// Bind socket to this host.
    #[arg(long, default_value = "0.0.0.0")]
    pub host: String,
    /// Bind socket to this port; default: the first device's PORT.
    #[arg(long, value_parser = parse_python_int, allow_negative_numbers = true)]
    pub port: Option<i64>,
    /// Allow forwarding of IPS only if done by the given IP.
    #[arg(long)]
    pub forwarded_allow_ips: Option<String>,
}

/// The arguments of `start`
#[derive(Debug, Args)]
pub struct StartArgs {
    #[command(flatten)]
    pub env: EnvFiles,
    #[command(flatten)]
    pub api: ApiArgs,
    /// The number of workers for every device's postprocessing.
    #[arg(long, default_value = "1", value_parser = parse_python_int, allow_negative_numbers = true)]
    pub light_workers: i64,
}

/// The arguments of `serve`
#[derive(Debug, Args)]
pub struct ServeArgs {
    #[command(flatten)]
    pub env: EnvFiles,
    #[command(flatten)]
    pub api: ApiArgs,
}

/// Which work a worker does
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum WorkerKind {
    Heavy,
    Light,
}

/// The arguments of `worker`
#[derive(Debug, Args)]
pub struct WorkerArgs {
    #[command(flatten)]
    pub env: EnvFiles,
    /// heavy runs a device's preprocessing, executions and recalibrations; light runs every
    /// device's postprocessing.
    #[arg(long, value_enum)]
    pub kind: WorkerKind,
    /// The device a heavy worker runs; default: the first.
    #[arg(long)]
    pub device: Option<String>,
}

impl Command {
    /// The env files the command was given
    pub fn env_files(&self) -> &[PathBuf] {
        match self {
            Self::Start(args) => &args.env.env_files,
            Self::Serve(args) => &args.env.env_files,
            Self::Worker(args) => &args.env.env_files,
            Self::CheckGateLevel(args) => &args.env_files,
            Self::Provision(_)
            | Self::Register(_)
            | Self::Completions { .. }
            | Self::Manual { .. } => &[],
        }
    }
}

/// Parses the arguments after the program's name; an error, printed, exits with 2
pub fn parse(arguments: Vec<OsString>) -> Result<Cli, clap::Error> {
    let arguments =
        std::iter::once(OsString::from("qrace-runner")).chain(with_default_command(arguments));
    let cli = Cli::try_parse_from(arguments)?;
    if let Command::Start(args) = &cli.command
        && args.light_workers < 1
    {
        return Err(Cli::command().error(
            ErrorKind::ValueValidation,
            "--light-workers must be at least 1",
        ));
    }
    Ok(cli)
}

/// The arguments with start before them when they name no command
pub fn with_default_command(arguments: Vec<OsString>) -> Vec<OsString> {
    let names_one = arguments.iter().any(|argument| {
        argument.to_str().is_some_and(|argument| {
            matches!(argument, "-h" | "--help") || COMMANDS.contains(&argument)
        })
    });
    if names_one {
        return arguments;
    }
    let mut with_start = vec![OsString::from("start")];
    with_start.extend(arguments);
    with_start
}

/// An integer as Python's `int` reads one: in surrounding space, with a sign, and with
/// underscores between digits
fn parse_python_int(text: &str) -> Result<i64, String> {
    let trimmed = text.trim();
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    let is_grouped = digits
        .split('_')
        .all(|group| !group.is_empty() && group.bytes().all(|byte| byte.is_ascii_digit()));
    let invalid = || format!("invalid int value: '{text}'");
    if !is_grouped {
        return Err(invalid());
    }
    trimmed
        .replace('_', "")
        .parse()
        .map_err(|_: ParseIntError| invalid())
}
