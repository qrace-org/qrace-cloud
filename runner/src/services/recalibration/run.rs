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

//! A device's recalibration as its heavy worker runs it, when one is due

use std::sync::PoisonError;
use std::time::Duration;

use chrono::{TimeDelta, Utc};
use tokio::sync::mpsc;

use crate::libs::circuits::{CircuitPool, PoolError};
use crate::libs::config::device_parameters::DeviceCalibration;
use crate::libs::config::pyrepr::repr_of;
use crate::libs::db::{Db, DbError, FileLock};
use crate::libs::executor::{Cancellation, Executor, ExecutorError, SharedExecutor, Update};
use crate::libs::scheduler::Limits;
use crate::services::bookings;
use crate::services::devices::{DeviceResources, DevicesError, StartupError, parameters};
use crate::services::recalibration;
use crate::services::recalibration::Claimed;

/// How often the database is asked whether an admin cancelled the recalibration under way
const CANCEL_POLL_INTERVAL: Duration = Duration::from_secs(1);
/// What a cancelled recalibration records as its error
const CANCELLED_BY_ADMIN: &str = "cancelled by an admin";

/// Why a recalibration failed
#[derive(Debug, thiserror::Error)]
pub enum RecalibrationError {
    #[error(transparent)]
    Executor(#[from] ExecutorError),
    #[error(transparent)]
    Pool(#[from] PoolError),
    #[error(transparent)]
    Devices(#[from] DevicesError),
    #[error(transparent)]
    Db(#[from] DbError),
    /// an admin asked for it to stop
    #[error("cancelled by an admin")]
    Cancelled,
    #[error("{0}")]
    Other(String),
}

impl RecalibrationError {
    /// The error as Python's `repr` writes the exception it stands for
    pub fn repr(&self) -> String {
        match self {
            Self::Executor(error) => error.repr(),
            error => repr_of("RuntimeError", &error.to_string()),
        }
    }
}

/// Recalibrates the device if one is due, having first scheduled the next
pub async fn run_due(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
) -> Result<bool, DbError> {
    let claimed = claim_next(device).await?;
    let Some(claimed) = claimed else {
        return Ok(false);
    };
    let ending = run_claimed(device, pool, limits, &claimed).await?;
    let (status, error) = log_ending(&ending);
    recalibration::end(&device.db, &claimed.id, status, error, Utc::now()).await?;
    Ok(true)
}

/// How a recalibration ended
enum Ending {
    Finished,
    Failed(Failure),
    Cancelled,
}

/// What went wrong: the message that is logged, and what is recorded as the row's error,
/// which is Python's `repr` of an exception
struct Failure {
    message: String,
    recorded: String,
}

/// Deletes the device's recalibrations that ended over QRACE_RUNNER_RECALIBRATIONS_TTL ago, but the
/// last that ended of each recipe, and of the full recalibration
pub async fn delete_expired(device: &DeviceResources) -> Result<(), DbError> {
    let milliseconds = (device.settings.recalibrations_ttl * 1e3) as i64;
    let Some(ttl) = TimeDelta::try_milliseconds(milliseconds) else {
        return Ok(());
    };
    if let Some(expired_at) = Utc::now().checked_sub_signed(ttl) {
        recalibration::delete_ended_before(&device.db, device.name(), expired_at).await?;
    }
    Ok(())
}

/// Fails the device's recalibrations that a worker started and stopped before they ended,
/// unless one is running, which holds the executor's lock
pub async fn fail_abandoned(device: &DeviceResources) -> Result<(), StartupError> {
    let file = device.executor_lock_file();
    let lock = FileLock::try_acquire(&file)
        .map_err(|error| StartupError::Other(format!("{}: {error}", file.display())))?;
    let Some(_lock) = lock else {
        tracing::warn!("a recalibration is running, so none was abandoned");
        return Ok(());
    };
    recalibration::fail_started(
        &device.db,
        device.name(),
        "the worker running it stopped before it ended",
        Utc::now(),
    )
    .await?;
    Ok(())
}

/// Claims the device's recalibration due first of those that end before the next booking for
/// calibration, having scheduled the next of one that repeats
async fn claim_next(device: &DeviceResources) -> Result<Option<Claimed>, DbError> {
    let next_id = uuid::Uuid::new_v4().to_string();
    let recipes: Vec<&str> = device
        .runner_config
        .recipes
        .keys()
        .map(String::as_str)
        .collect();
    let now = Utc::now();
    let booking = bookings::next_calibration(&device.db, device.name(), now).await?;
    let free_until = booking.map(|booking| booking.start_utc);
    recalibration::claim_due(
        &device.db,
        device.name(),
        &next_id,
        now,
        free_until,
        &recipes,
    )
    .await
}

/// Runs the recalibration claimed, of its recipe's nodes if it is one
async fn run_claimed(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
    claimed: &Claimed,
) -> Result<Ending, DbError> {
    let mut nodes = None;
    if let Some(name) = &claimed.recipe {
        let Some(recipe) = device.runner_config.recipes.get(name) else {
            let message = format!("recipe '{name}' is not configured");
            let recorded = message.clone();
            return Ok(Ending::Failed(Failure { message, recorded }));
        };
        nodes = Some(recipe.nodes.clone());
    }
    let failure = recalibrate_within_limit(device, pool, limits, &claimed.id, nodes).await;
    let Some(failure) = failure else {
        return Ok(Ending::Finished);
    };
    // one asked to stop ends as cancelled, however it stopped
    if recalibration::is_cancel_requested(&device.db, &claimed.id).await? {
        return Ok(Ending::Cancelled);
    }
    Ok(Ending::Failed(failure))
}

/// Recalibrates the device within its time limit; none if it succeeded
async fn recalibrate_within_limit(
    device: &DeviceResources,
    pool: &CircuitPool,
    limits: &mut Limits,
    id: &str,
    nodes: Option<Vec<String>>,
) -> Option<Failure> {
    let limit = device.settings.max_recalibration_queue_time;
    let outcome = limits
        .run(
            limit,
            device.settings.cloud_response_timeout,
            recalibrate(device, pool, id, nodes),
            || pool.until_free(),
        )
        .await;
    match outcome {
        Some(Ok(())) => None,
        Some(Err(error)) => Some(Failure {
            message: error.to_string(),
            recorded: error.repr(),
        }),
        None => {
            let message = describe_overrun(limit);
            let recorded = repr_of("TimeLimitReached", &message);
            Some(Failure { message, recorded })
        }
    }
}

/// Why a recalibration that ran out of time failed
fn describe_overrun(seconds: i64) -> String {
    format!("took longer than {seconds} seconds")
}

/// Logs a recalibration that did not finish, and gets the status and error its row records
fn log_ending(ending: &Ending) -> (&'static str, Option<&str>) {
    match ending {
        Ending::Finished => ("finished", None),
        Ending::Failed(failure) => {
            tracing::error!("recalibration failed: {}", failure.message);
            ("failed", Some(failure.recorded.as_str()))
        }
        Ending::Cancelled => {
            tracing::info!("recalibration {CANCELLED_BY_ADMIN}");
            ("cancelled", Some(CANCELLED_BY_ADMIN))
        }
    }
}

/// Recalibrates the device, and saves and sends the cloud the calibration it found, unless an
/// admin cancels it first
async fn recalibrate(
    device: &DeviceResources,
    pool: &CircuitPool,
    id: &str,
    nodes: Option<Vec<String>>,
) -> Result<(), RecalibrationError> {
    let executor = get_executor(device)?;
    // so that the recalibration runs without interference
    let _lock = device
        .lock_executor()
        .await
        .map_err(|error| RecalibrationError::Other(error.to_string()))?;
    let found = find_calibration(device, pool, &executor, id, nodes).await?;
    if let Some(calibration) = found {
        let calibration = pool
            .run(move || {
                run_with_executor(&executor, |executor| {
                    keep_with_pulses(executor, calibration)
                })
            })
            .await??;
        save_calibration(device, calibration).await?;
    }
    Ok(())
}

/// The device's executor, which only its heavy worker has
fn get_executor(device: &DeviceResources) -> Result<SharedExecutor, RecalibrationError> {
    device
        .executor
        .clone()
        .ok_or_else(|| RecalibrationError::Other("the device has no executor".to_owned()))
}

/// Runs the recalibration on the executor, recording how its nodes go and stopping it if an admin
/// cancels it; none if it found no new calibration. Nothing of what it found is kept yet
async fn find_calibration(
    device: &DeviceResources,
    pool: &CircuitPool,
    executor: &SharedExecutor,
    id: &str,
    nodes: Option<Vec<String>>,
) -> Result<Option<DeviceCalibration>, RecalibrationError> {
    check_not_cancelled(&device.db, id).await?;
    let cancellation = Cancellation::default();
    let executor = executor.clone();
    let watched = cancellation.clone();
    let (updates_sender, updates_receiver) = mpsc::unbounded_channel();
    // on a thread of the pool, as the executor's work does not yield to other tasks
    let run = pool.run(move || {
        run_with_executor(&executor, |executor| {
            executor.recalibrate(nodes.as_deref(), &watched, &mut |update| {
                // nobody hears it once the recalibration has run out of time
                let _ = updates_sender.send(update);
            })
        })
    });
    // `select!` polls both until the run ends; the watch never does, and is dropped with it
    let cancellable_run = async {
        tokio::select! {
            found = run => found,
            () = cancel_when_asked(&device.db, id, &cancellation) => unreachable!("it never ends"),
        }
    };
    let (found, ()) = tokio::join!(
        cancellable_run,
        record_updates(&device.db, id, updates_receiver)
    );
    // first, as a run that was stopped ends in an error, and one that was not quite stopped
    // in a calibration, neither of which counts
    check_not_cancelled(&device.db, id).await?;
    Ok(found??)
}

/// Stops with an error where an admin has cancelled the recalibration
async fn check_not_cancelled(db: &Db, id: &str) -> Result<(), RecalibrationError> {
    if recalibration::is_cancel_requested(db, id).await? {
        return Err(RecalibrationError::Cancelled);
    }
    Ok(())
}

/// Passes an admin's cancellation on to the run, for as long as this is polled
// the API, another process, records the request in the database
async fn cancel_when_asked(db: &Db, id: &str, cancellation: &Cancellation) {
    loop {
        tokio::time::sleep(CANCEL_POLL_INTERVAL).await;
        match recalibration::is_cancel_requested(db, id).await {
            // asked again each time, as the tuner ignores a stop between its runs
            Ok(true) => cancellation.request(),
            Ok(false) => {}
            Err(error) => tracing::warn!("cannot read whether to cancel: {error}"),
        }
    }
}

/// Records how the nodes of the run go and what they find, until the run has dropped the sender
async fn record_updates(db: &Db, id: &str, mut updates: mpsc::UnboundedReceiver<Update>) {
    while let Some(update) = updates.recv().await {
        if let Err(error) = record_update(db, id, &update).await {
            tracing::warn!("cannot record how the recalibration goes: {error}");
        }
    }
}

/// Records what one update tells
async fn record_update(db: &Db, id: &str, update: &Update) -> Result<(), DbError> {
    // first, so that a node that is known to have ended has its results
    if let Some(found) = &update.found {
        recalibration::insert_results(db, id, found).await?;
    }
    recalibration::update_nodes(db, id, &update.nodes).await
}

/// Runs `work` with the executor to itself
// the executor is behind a `Mutex`, shared with the worker's other stages, and is a
// `Box<dyn Executor>`: a qrace-control or a simulated one. A lock that a panicking thread held
// is taken all the same (`into_inner`)
fn run_with_executor<T>(
    executor: &SharedExecutor,
    work: impl FnOnce(&mut Box<dyn Executor>) -> T,
) -> T {
    work(&mut executor.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Keeps the calibration on the executor, and gets it with its pulses added
fn keep_with_pulses(
    executor: &mut Box<dyn Executor>,
    calibration: DeviceCalibration,
) -> Result<DeviceCalibration, ExecutorError> {
    executor.keep_calibration(&calibration)?;
    executor.add_pulse_calibration(calibration)
}

/// Saves the device's new calibration and sends it to the cloud
async fn save_calibration(
    device: &DeviceResources,
    calibration: DeviceCalibration,
) -> Result<(), RecalibrationError> {
    let name = &device.runner_config.general_config.name;
    parameters::publish_calibration(&device.db, device.cloud.as_deref(), name, calibration).await?;
    Ok(())
}
