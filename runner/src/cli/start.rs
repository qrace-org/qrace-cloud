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

//! `qrace-runner start`: the API and the workers as child processes, a stopped worker restarted
//! alone, and all stopped when the API stops, so that the service manager restarts the
//! runner whole

use std::env;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::signal::unix::{SignalKind, signal};
use zeroize::Zeroizing;

use crate::cli::StartArgs;
use crate::cli::job_keys::KEY_GIVEN_ENV;
use crate::cli::worker::SUPERVISED_ENV;
use crate::libs::config::Devices;
use crate::libs::crypto::KeyPair;
use crate::libs::supervisor::{
    ApiHealth, ApiProcess, SupervisedWorker, Timing, format_line, supervise, systemd,
};

/// Runs the runner until it is told to stop, or its API stops, which is an error
pub fn run(devices: &Devices, args: &StartArgs) -> Result<(), String> {
    let binary = env::current_exe().map_err(|error| error.to_string())?;
    let env_files = resolve_paths(&args.env.env_files)?;
    let timing = Timing::default();
    let should_stop = watch_stop_signals()?;
    // made anew at each start and written nowhere, so that what is on the disk opens no encrypted job
    let job_keys = KeyPair::generate().write_private();
    let mut workers = get_workers(devices, args, &binary, &env_files, timing, &job_keys);
    start_workers(&mut workers)?;
    let api = match start_api(devices, args, &binary, &env_files, timing, &job_keys) {
        Ok(api) => api,
        Err(error) => {
            stop_workers(&mut workers, timing);
            return Err(format!("cannot start the api process: {error}"));
        }
    };
    systemd::notify("READY=1");
    supervise_until_stopped(&mut workers, api, timing, &should_stop)
}

/// The name and arguments of each worker: a heavy worker for each device, in the devices'
/// order, then the light workers
pub fn worker_specs(devices: &Devices, light_workers: i64) -> Vec<(String, Vec<String>)> {
    let heavy = devices.names().into_iter().map(|device| {
        (
            format!("heavy worker of {device}"),
            get_worker_arguments("heavy", Some(device)),
        )
    });
    let light = (1..=light_workers).map(|number| {
        (
            format!("light worker {number}"),
            get_worker_arguments("light", None),
        )
    });
    heavy.chain(light).collect()
}

/// The files' absolute paths, which the children find from anywhere
fn resolve_paths(files: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    files
        .iter()
        .map(|file| {
            file.canonicalize()
                .map_err(|error| format!("{}: {error}", file.display()))
        })
        .collect()
}

/// Set on SIGTERM or SIGINT, after which the children are stopped
// an `Arc`, as the thread that waits for the signal and the supervisor both hold the flag
fn watch_stop_signals() -> Result<Arc<AtomicBool>, String> {
    let flag = Arc::new(AtomicBool::new(false));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let (terminate_signal, interrupt_signal) = {
        let _guard = runtime.enter();
        (
            signal(SignalKind::terminate()).map_err(|error| error.to_string())?,
            signal(SignalKind::interrupt()).map_err(|error| error.to_string())?,
        )
    };
    let set = flag.clone();
    std::thread::spawn(move || {
        let (mut terminate_signal, mut interrupt_signal) = (terminate_signal, interrupt_signal);
        runtime.block_on(async {
            tokio::select! {
                _ = terminate_signal.recv() => {}
                _ = interrupt_signal.recv() => {}
            }
        });
        set.store(true, Ordering::SeqCst);
    });
    Ok(flag)
}

/// The workers to supervise, not yet started
fn get_workers(
    devices: &Devices,
    args: &StartArgs,
    binary: &Path,
    env_files: &[PathBuf],
    timing: Timing,
    job_keys: &Zeroizing<String>,
) -> Vec<SupervisedWorker> {
    // a light worker loads every device, so the longest any of them allows
    let start_seconds = devices
        .iter()
        .map(|settings| settings.max_worker_start_time)
        .max()
        .unwrap_or_default() as f64;
    let mut workers = Vec::new();
    for (name, worker_args) in worker_specs(devices, args.light_workers) {
        let command = get_command_factory(binary, env_files, worker_args, true);
        let worker = SupervisedWorker::new(name, command, start_seconds, timing);
        workers.push(worker.with_secret(job_keys.clone()));
    }
    workers
}

/// The arguments of a `qrace-runner worker` of the kind, and of the device if it has one of its own
fn get_worker_arguments(kind: &str, device: Option<&str>) -> Vec<String> {
    let mut arguments = vec!["worker".to_owned(), "--kind".to_owned(), kind.to_owned()];
    if let Some(device) = device {
        arguments.push(format!("--device={device}"));
    }
    arguments
}

/// A function that makes the command of a child process of the arguments and env files
// a function rather than one `Command`, as the supervisor makes a new one at each restart; it
// owns copies of its inputs (`'static`) and may move to another thread (`Send`)
fn get_command_factory(
    binary: &Path,
    env_files: &[PathBuf],
    arguments: Vec<String>,
    is_supervised: bool,
) -> impl Fn() -> Command + Send + 'static {
    let binary = binary.to_owned();
    let env_files = env_files.to_vec();
    move || {
        let mut command = Command::new(&binary);
        // systemd listens to this process alone, and logs a complaint about any other
        command
            .args(&arguments)
            .env_remove("NOTIFY_SOCKET")
            .env(KEY_GIVEN_ENV, "1");
        for file in &env_files {
            command.arg("--env-file").arg(file);
        }
        if !env_files.is_empty() {
            let joined = env::join_paths(&env_files).unwrap_or_default();
            command.env("QRACE_RUNNER_ENV_FILE", joined);
        }
        if is_supervised {
            command.env(SUPERVISED_ENV, "1");
        } else {
            command.env_remove(SUPERVISED_ENV).stdin(Stdio::piped());
        }
        command
    }
}

/// Starts each worker's process
fn start_workers(workers: &mut [SupervisedWorker]) -> Result<(), String> {
    for worker in workers {
        worker
            .start()
            .map_err(|error| format!("cannot start the {} process: {error}", worker.name))?;
    }
    Ok(())
}

/// Starts `qrace-runner serve` as a child process, whose health is then asked over HTTP
fn start_api(
    devices: &Devices,
    args: &StartArgs,
    binary: &Path,
    env_files: &[PathBuf],
    timing: Timing,
    job_keys: &str,
) -> std::io::Result<ApiProcess> {
    let port = args.api.port.unwrap_or(devices.default_device().port);
    let mut api_args = vec![
        "serve".to_owned(),
        "--host".to_owned(),
        args.api.host.clone(),
        format!("--port={port}"),
    ];
    if let Some(trusted) = &args.api.forwarded_allow_ips {
        api_args.push(format!("--forwarded-allow-ips={trusted}"));
    }
    let mut child = get_command_factory(binary, env_files, api_args, false)().spawn()?;
    if let Some(mut input) = child.stdin.take() {
        // one that has stopped already is found to have by the supervisor
        let _ = input.write_all(format_line(job_keys).as_bytes());
    }
    let health = ApiHealth::new(&args.api.host, port, timing.health_timeout);
    Ok(ApiProcess { child, health })
}

/// Stops the workers, as when the API could not be started
fn stop_workers(workers: &mut [SupervisedWorker], timing: Timing) {
    supervise(workers, None, timing, &AtomicBool::new(true), |_| {});
}

/// Keeps the processes running until told to stop; an error if the API stopped by itself
fn supervise_until_stopped(
    workers: &mut [SupervisedWorker],
    api: ApiProcess,
    timing: Timing,
    should_stop: &AtomicBool,
) -> Result<(), String> {
    let stopped = supervise(workers, Some(api), timing, should_stop, systemd::notify);
    match stopped {
        None => Ok(()),
        Some(stopped) => Err(format!(
            "the {} process stopped with exit code {}",
            stopped.name, stopped.code
        )),
    }
}
