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

//! The tasks of a job's stages, each on the device's executor

use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::time::Duration;

use zeroize::Zeroizing;

use crate::libs::calibrator::Cancellation;
use crate::libs::circuits::{CircuitPool, PoolError};
use crate::libs::config;
use crate::libs::config::device_parameters::DeviceCalibration;
use crate::libs::config::pyjson::to_model_json;
use crate::libs::config::pyrepr::repr_of;
use crate::libs::crypto::{JobKey, JobPart, NotOpened};
use crate::libs::db::{DbError, FileLock};
use crate::libs::executor::{Executor, ExecutorError, SharedExecutor, UNEXPECTED_ERROR};
use crate::libs::results;
use crate::libs::results::{MeasLevel, QuantumJob, ResultsError, get_job_result, read_sealed_job};
use crate::services::devices::{DeviceResources, DevicesError, parameters};
use crate::services::jobs::stages::{mark_job_failed, update_job_stage};
use crate::services::jobs::{
    Job, JobError, JobFile, JobResult, JobResultCircuit, JobStatus, Memory, Reason, Stage,
    store_of, updates,
};

/// How often a running job asks whether it is cancelled
const CANCEL_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Why a stage did not finish
#[derive(Debug, thiserror::Error)]
pub enum TaskError {
    /// The job was deleted while the worker had it
    #[error("'{0}' not found")]
    Deleted(String),
    #[error("cancelled")]
    Cancelled,
    /// A job file the runner does not take, with pydantic's message
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Executor(#[from] ExecutorError),
    #[error(transparent)]
    Job(JobError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Pool(#[from] PoolError),
    #[error(transparent)]
    Results(#[from] ResultsError),
    #[error(transparent)]
    NotOpened(#[from] NotOpened),
    #[error("{0}")]
    Other(String),
}

impl From<DevicesError> for TaskError {
    fn from(error: DevicesError) -> Self {
        match error {
            DevicesError::Db(error) => Self::Db(error),
            error => Self::Other(error.to_string()),
        }
    }
}

impl From<JobError> for TaskError {
    fn from(error: JobError) -> Self {
        match error {
            JobError::NotFound(job_id) => Self::Deleted(job_id),
            error => Self::Job(error),
        }
    }
}

impl TaskError {
    /// The error as Python's `repr` writes the exception it stands for
    pub fn repr(&self) -> String {
        let message = self.to_string();
        match self {
            // the runner's own errors, whose repr is their name and message
            Self::Deleted(_) => format!("ItemNotFoundError: {message}"),
            Self::Cancelled => format!("JobAlreadyCancelled: {message}"),
            Self::Invalid(_) => repr_of("ValidationError", &message),
            Self::Executor(error) => error.repr(),
            _ => repr_of("RuntimeError", &message),
        }
    }

    /// The reason a job that failed of this gives, encrypted with its key, if it has one, where it may quote
    /// its circuits
    fn get_failure_reason(&self, key: Option<&JobKey>) -> Reason {
        let reason = match self {
            Self::Invalid(message) => message.clone(),
            Self::Executor(error) => error.failure_reason(),
            _ => return Reason::from(UNEXPECTED_ERROR),
        };
        match key {
            Some(key) if reason != UNEXPECTED_ERROR => {
                Reason::Sealed(key.seal_text(JobPart::Reason, &reason))
            }
            _ => Reason::Plain(reason),
        }
    }
}

/// Prepares the job for execution, setting its estimated duration. What it keeps of a job that has a key is
/// encrypted with it, as in the other stages
pub async fn preprocess(
    device: &DeviceResources,
    pool: &CircuitPool,
    job: &Job,
    key: Option<&JobKey>,
    job_file: &Path,
) -> Result<Job, TaskError> {
    let outcome = preprocess_job(device, pool, job, key, job_file).await;
    fail_on_error(device, &job.job_id, key, outcome).await
}

/// Runs the preprocessed job, and gets the path of its results file
pub async fn execute(
    device: &DeviceResources,
    pool: &CircuitPool,
    job: &Job,
    key: Option<&JobKey>,
) -> Result<PathBuf, TaskError> {
    let outcome = execute_job(device, pool, job, key).await;
    fail_on_error(device, &job.job_id, key, outcome).await
}

/// Makes the job's result from its results file, and tells the cloud
pub async fn postprocess(
    device: &DeviceResources,
    pool: &CircuitPool,
    job: &Job,
    key: Option<&JobKey>,
    results_file: &Path,
) -> Result<(), TaskError> {
    tracing::info!("Postprocessing logfile {}", results_file.display());
    let new_file = move_to_log_files(device, results_file)?;
    update_job_stage(&store_of(device), &job.job_id, Stage::PstProcW).await?;
    let result = read_result(device, pool, key, new_file).await?;
    end_successfully(device, &job.job_id, key, result).await
}

/// Fails the job, and tells the cloud, on an error but its cancellation; either way it is given back
async fn fail_on_error<T>(
    device: &DeviceResources,
    job_id: &str,
    key: Option<&JobKey>,
    outcome: Result<T, TaskError>,
) -> Result<T, TaskError> {
    let error = match outcome {
        Ok(value) => return Ok(value),
        Err(error) => error,
    };
    match &error {
        TaskError::Cancelled => {
            tracing::error!("{error}");
            return Err(error);
        }
        TaskError::Invalid(_) | TaskError::Executor(ExecutorError::Circuit(_)) => {}
        // an error may quote the circuits
        _ if key.is_some() => tracing::error!("job {job_id} failed"),
        _ => tracing::error!("Job failed\nJob execution failed. exp: {error}"),
    }
    if let Some(job) = mark_job_failed(device, job_id, error.get_failure_reason(key)).await? {
        updates::send(&device.db, device.cloud.as_deref(), &job).await?;
    }
    Err(error)
}

/// Reads the job's file and estimates how long the job takes
async fn preprocess_job(
    device: &DeviceResources,
    pool: &CircuitPool,
    job: &Job,
    key: Option<&JobKey>,
    job_file: &Path,
) -> Result<Job, TaskError> {
    let bytes = std::fs::read(job_file).map_err(|error| to_file_error(job_file, error))?;
    let bytes = match key {
        Some(key) => key.open_file(JobPart::Circuits, &bytes)?,
        None => bytes.into(),
    };
    let file = JobFile::from_json(&bytes).map_err(TaskError::Invalid)?;
    update_job_stage(&store_of(device), &job.job_id, Stage::PreProcW).await?;
    let duration = estimate_duration(device, pool, key, file).await?;
    let job = store_of(device)
        .update(&job.job_id, |job| job.estimated_duration = Some(duration))
        .await?;
    Ok(job)
}

/// The error of a file that could not be worked with
fn to_file_error(path: &Path, error: std::io::Error) -> TaskError {
    TaskError::Other(format!("{}: {error}", path.display()))
}

/// Compiles the job's circuits, in a folder of the executor's data it records for the job,
/// and gets the seconds they would take
async fn estimate_duration(
    device: &DeviceResources,
    pool: &CircuitPool,
    key: Option<&JobKey>,
    file: JobFile,
) -> Result<f64, TaskError> {
    let executor = get_executor(device)?;
    let _lock = lock_executor(device).await?;
    let shared = executor.clone();
    let (tuid, folder) = pool
        .run(move || run_with_executor(&shared, |executor| executor.create_experiment_folder()))
        .await??;
    // before compiling, which may fail, so that the folder goes with the job anyway
    store_of(device)
        .set_experiment_folder(&file.job_id, &folder.display().to_string())
        .await?;
    let results_folder = device.settings.preprocessed_job_pool();
    let key = key.cloned();
    let duration = pool
        .run_quietly_if(key.is_some(), move || {
            run_with_executor(&executor, |executor| {
                let (params, job_id) = (&file.params, &file.job_id);
                executor.preprocess(params, job_id, &results_folder, tuid, key.as_ref())
            })
        })
        .await??;
    Ok(duration)
}

/// The device's executor, which a worker has and an API process does not
fn get_executor(device: &DeviceResources) -> Result<SharedExecutor, TaskError> {
    device
        .executor
        .clone()
        .ok_or_else(|| TaskError::Other("the device has no executor".to_owned()))
}

/// Takes the lock that lets one process at a time use the device's instruments
async fn lock_executor(device: &DeviceResources) -> Result<FileLock, TaskError> {
    device
        .lock_executor()
        .await
        .map_err(|error| TaskError::Other(error.to_string()))
}

/// Runs `work` with the executor to itself
// the executor is behind a `Mutex`, shared with recalibration, and is a `Box<dyn Executor>`:
// a qrace-control or a simulated one. A lock that a panicking thread held is taken all the same
// (`into_inner`)
fn run_with_executor<T>(
    executor: &SharedExecutor,
    work: impl FnOnce(&mut Box<dyn Executor>) -> T,
) -> T {
    work(&mut executor.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Runs the preprocessed job, unless it is cancelled meanwhile
async fn execute_job(
    device: &DeviceResources,
    pool: &CircuitPool,
    job: &Job,
    key: Option<&JobKey>,
) -> Result<PathBuf, TaskError> {
    let job_id = job.job_id.clone();
    update_job_stage(&store_of(device), &job_id, Stage::ExecW).await?;
    let results_file = {
        // so that nothing else runs on the device meanwhile
        let executor = get_executor(device)?;
        let _lock = lock_executor(device).await?;
        run_until_cancelled(device, pool, executor, &job_id, key).await
    };
    // first, as a run that was stopped ends in an error
    if store_of(device).get_one(&job_id).await?.status == JobStatus::Cancelled {
        // its project pays for the time that it ran
        let job = update_job_stage(&store_of(device), &job_id, Stage::PstProcQ).await?;
        updates::send(&device.db, device.cloud.as_deref(), &job).await?;
        return Err(TaskError::Cancelled);
    }
    let results_file = results_file??;
    tracing::info!("Job executed successfully");
    Ok(results_file)
}

/// Runs the preprocessed job on the device, and stops it if it is cancelled meanwhile
async fn run_until_cancelled(
    device: &DeviceResources,
    pool: &CircuitPool,
    executor: SharedExecutor,
    job_id: &str,
    key: Option<&JobKey>,
) -> Result<Result<PathBuf, ExecutorError>, PoolError> {
    let inputs = device.settings.preprocessed_job_pool();
    let id = job_id.to_owned();
    let cancellation = Cancellation::default();
    let watched = cancellation.clone();
    let key = key.cloned();
    let run = pool.run_quietly_if(key.is_some(), move || {
        run_with_executor(&executor, |executor| {
            executor.run(&id, &inputs, &watched, key.as_ref())
        })
    });
    // `select!` polls both until the run ends; the watch never does, and is dropped with it
    tokio::select! {
        results = run => results,
        () = cancel_when_asked(device, job_id, &cancellation) => unreachable!("it never ends"),
    }
}

/// Stops the run of a job that is cancelled, for as long as this is polled
// the API, another process, records the cancellation in the database
async fn cancel_when_asked(device: &DeviceResources, job_id: &str, cancellation: &Cancellation) {
    loop {
        match store_of(device).get_one(job_id).await {
            Ok(job) if job.status == JobStatus::Cancelled => cancellation.request(),
            Ok(_) => {}
            Err(error) => tracing::warn!("cannot read whether to cancel: {error}"),
        }
        tokio::time::sleep(CANCEL_POLL_INTERVAL).await;
    }
}

/// Moves the results file among the log files that users can download
fn move_to_log_files(device: &DeviceResources, results_file: &Path) -> Result<PathBuf, TaskError> {
    let folder = device.settings.log_file_pool();
    let stem = results_file
        .file_stem()
        .ok_or_else(|| TaskError::Other("the results file has no name".to_owned()))?;
    std::fs::create_dir_all(&folder).map_err(|error| to_file_error(&folder, error))?;
    let new_file = folder.join(stem).with_extension("npz");
    std::fs::rename(results_file, &new_file).map_err(|error| to_file_error(results_file, error))?;
    tracing::info!("Moved the logfile to {}", new_file.display());
    Ok(new_file)
}

/// The job's result, made of what its results file holds, on a thread of the pool
async fn read_result(
    device: &DeviceResources,
    pool: &CircuitPool,
    key: Option<&JobKey>,
    file: PathBuf,
) -> Result<JobResult, TaskError> {
    let quantum_job = read_quantum_job(device, pool, key, file).await?;
    let calibration = if quantum_job.meas_level == MeasLevel::Discriminated {
        Some(fetch_calibration(device).await?)
    } else {
        None
    };
    let result = pool
        .run_quietly_if(key.is_some(), move || {
            get_job_result(&quantum_job, calibration.as_ref())
        })
        .await??;
    Ok(convert_result(result))
}

/// The job of a results file, which is opened with the job's key if it has one
async fn read_quantum_job(
    device: &DeviceResources,
    pool: &CircuitPool,
    key: Option<&JobKey>,
    file: PathBuf,
) -> Result<QuantumJob, TaskError> {
    let quantum_job = match key.cloned() {
        Some(key) => {
            pool.run_quietly_if(true, move || read_sealed_job(&file, &key))
                .await??
        }
        None => {
            // the pool's thread gets its own handle to the reader (an `Arc`)
            let read = device.read_results.clone();
            pool.run(move || read(&file)).await??
        }
    };
    Ok(quantum_job)
}

/// Marks the job successful with its result, and tells the cloud, unless it has already ended
async fn end_successfully(
    device: &DeviceResources,
    job_id: &str,
    key: Option<&JobKey>,
    result: JobResult,
) -> Result<(), TaskError> {
    let (result, sealed_result) = match key {
        Some(key) => {
            let text = Zeroizing::new(to_model_json(&result).map_err(JobError::from)?);
            (None, Some(key.seal_text(JobPart::Result, &text)))
        }
        None => (Some(result), None),
    };
    let url = format!("{}/logfiles/{job_id}", device.settings.machine_root_url);
    let now = config::datetime::utc_now_str();
    let ended = store_of(device)
        .mark_ended(job_id, |job| {
            job.status = JobStatus::Successful;
            job.result = result;
            job.sealed_result = sealed_result;
            job.download_url = Some(url);
            job.updated_at = Some(now);
        })
        .await;
    match ended {
        Ok(job) => updates::send(&device.db, device.cloud.as_deref(), &job).await?,
        Err(JobError::AlreadyEnded(..)) => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

/// The device's calibration, as the database has it
async fn fetch_calibration(device: &DeviceResources) -> Result<DeviceCalibration, TaskError> {
    let name = &device.runner_config.general_config.name;
    Ok(parameters::calibration(&device.db, name).await?)
}

/// The result as the job keeps it
fn convert_result(result: results::JobResult) -> JobResult {
    let memory = match result.memory {
        results::Memory::Hex(shots) => Memory::Hex(shots),
        results::Memory::Iq(experiments) => {
            let mut lists = Vec::new();
            for shots in experiments {
                let mut shot_lists = Vec::new();
                for points in shots {
                    // each point, a pair of numbers, becomes a list of two
                    let points = points.into_iter().map(|point| point.to_vec()).collect();
                    shot_lists.push(points);
                }
                lists.push(shot_lists);
            }
            Memory::Iq(lists)
        }
    };
    let circuits = result
        .circuits
        .into_iter()
        .map(|circuit| JobResultCircuit {
            name: circuit.name,
            num_clbits: i64::try_from(circuit.num_clbits).unwrap_or(i64::MAX),
        })
        .collect();
    JobResult {
        memory,
        shots: Some(i64::try_from(result.shots).unwrap_or(i64::MAX)),
        meas_level: Some(result.meas_level),
        meas_return: Some(result.meas_return.to_owned()),
        circuits: Some(circuits),
    }
}
