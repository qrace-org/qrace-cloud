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

//! `qrace-runner worker`: runs the heavy work of one device, or every device's postprocessing

mod dispatcher;
mod load;

use std::env;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;

use crate::libs::circuits::CircuitPool;
use crate::libs::config::{DeviceSettings, Devices};
use crate::libs::crypto::KeyPair;
use crate::libs::scheduler::{Scheduler, StopHandle, WorkerDeadline};
use crate::libs::supervisor::{STUCK_EXIT_CODE, start_own_watchdog, systemd};
use crate::services::devices::DeviceResources;
pub use dispatcher::{DispatchError, Dispatcher};
pub use load::load;
use tokio::signal::unix::{SignalKind, signal};
use tracing_subscriber::filter::Targets;

use crate::cli::job_keys;
use crate::cli::logs::{parse_level, set_up_logging};
use crate::cli::{WorkerArgs, WorkerKind};

/// The env variable that tells a worker that `qrace-runner start` runs it, reading its deadlines from
/// its standard input
pub const SUPERVISED_ENV: &str = "QRACE_RUNNER_SUPERVISED_WORKER";

/// Runs the worker until told to stop
pub fn run(devices: &Devices, args: &WorkerArgs) -> Result<(), String> {
    let is_heavy = args.kind == WorkerKind::Heavy;
    // the first thing on the standard input, which the deadlines then go out on
    let job_keys = job_keys::read_given()?.map(Arc::new);
    let is_supervised = env::var_os(SUPERVISED_ENV).is_some_and(|value| value == "1");
    let own = find_own_device(devices, args);
    let deadline = start_deadline(is_supervised, own)?;
    let level = parse_level(&devices.default_device().log_level);
    set_up_logging(Targets::new().with_default(level));
    // a light worker postprocesses the jobs of every device
    let settings: Vec<DeviceSettings> = if is_heavy {
        vec![own.clone()]
    } else {
        devices.iter().cloned().collect()
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let is_stuck = runtime.block_on(run_worker(settings, args.kind, deadline, job_keys))?;
    if is_stuck {
        // the stage past its time limit cannot be ended otherwise, nor its instruments freed
        std::process::exit(STUCK_EXIT_CODE.into());
    }
    Ok(())
}

/// The settings of the device the arguments name, else of the default device
fn find_own_device<'d>(devices: &'d Devices, args: &WorkerArgs) -> &'d DeviceSettings {
    // the lifetime `'d` says that the settings returned are borrowed from `devices`
    if let Some(name) = args.device.as_deref()
        && let Some(settings) = devices.get(Some(name))
    {
        return settings;
    }
    devices.default_device()
}

/// The deadline that whoever watches the worker keeps it to; none where nobody watches
fn start_deadline(
    is_supervised: bool,
    own: &DeviceSettings,
) -> Result<Option<WorkerDeadline>, String> {
    if is_supervised {
        return Ok(Some(get_supervisor_deadline()?));
    }
    // run alone, as a unit's main process, it is watched by systemd rather than qrace-runner start
    Ok(systemd::watchdog_seconds()
        .map(|seconds| start_own_watchdog(seconds, own.max_worker_start_time as f64)))
}

/// The deadline that reports to the supervisor over the standard input, a socket
fn get_supervisor_deadline() -> Result<WorkerDeadline, String> {
    let socket = std::io::stdin()
        .as_fd()
        .try_clone_to_owned()
        .map_err(|error| format!("cannot reach the supervisor: {error}"))?;
    Ok(WorkerDeadline::reporting(UnixStream::from(socket)))
}

/// Loads the devices and runs their work until told to stop; whether a step got stuck
async fn run_worker(
    settings: Vec<DeviceSettings>,
    kind: WorkerKind,
    deadline: Option<WorkerDeadline>,
    job_keys: Option<Arc<KeyPair>>,
) -> Result<bool, String> {
    let is_heavy = kind == WorkerKind::Heavy;
    let pool = CircuitPool::new(1).map_err(|error| error.to_string())?;
    let mut devices = load_worker_devices(&settings, is_heavy, &pool).await?;
    for device in &mut devices {
        device.job_keys.clone_from(&job_keys);
    }
    let mut dispatcher = Dispatcher::new(devices, is_heavy, !is_heavy, pool);
    let mut scheduler = Scheduler::new(deadline);
    stop_on_sigterm(scheduler.stop_handle())?;
    // whatever the log level, as uvicorn announces its start
    let name = if is_heavy { "heavy" } else { "light" };
    println!("qrace-runner: the {name} worker is ready");
    systemd::notify("READY=1");
    let outcome = scheduler
        .run(&mut dispatcher, false, None)
        .await
        .map_err(|error| error.to_string())?;
    Ok(outcome.is_stuck)
}

/// Loads each device, a heavy worker's with its executor, or says why one does not load
async fn load_worker_devices(
    settings: &[DeviceSettings],
    is_heavy: bool,
    pool: &CircuitPool,
) -> Result<Vec<DeviceResources>, String> {
    let mut devices = Vec::new();
    for settings in settings {
        let device = load(settings, is_heavy, pool)
            .await
            .map_err(|error| error.to_string())?;
        devices.push(device);
    }
    Ok(devices)
}

/// As RQ's warm shutdown did, stops after the stage under way
fn stop_on_sigterm(stop: StopHandle) -> Result<(), String> {
    let mut terminate = signal(SignalKind::terminate()).map_err(|error| error.to_string())?;
    tokio::spawn(async move {
        while terminate.recv().await.is_some() {
            stop.stop();
        }
    });
    Ok(())
}
