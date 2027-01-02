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

//! A job's preprocessing and its run

use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::libs::calibrator::Cancellation;
use crate::libs::circuits::CircuitJobParams;
use crate::libs::crypto::{JobKey, JobPart};
use crate::libs::executor::{
    ExecutorError, ExperimentLogger, QraceControlExecutor, create_exp_folder, generate_tuid,
};
use crate::libs::results::{NativeConfig, QuantumJob, save_job, save_sealed_job};

/// What a preprocessed job keeps for its run, in the preprocessed jobs' folder
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentMetadata {
    pub tuid: String,
    pub params: CircuitJobParams,
    pub native_config: NativeConfig,
}

/// The file in the folder that keeps the job's experiments' metadata, from its
/// preprocessing to its run
pub fn get_expt_metadata_file(job_id: &str, folder: &Path) -> PathBuf {
    folder.join(format!("{job_id}-expt-metadata.json"))
}

/// Creates the folder in the executor's data of a new job's experiments, for
/// [`preprocess_circuits`] to be given its TUID
pub fn create_experiment_folder(data_dir: &Path) -> Result<(String, PathBuf), ExecutorError> {
    let tuid = generate_tuid();
    let folder = create_exp_folder(data_dir, &tuid)?;
    Ok((tuid, folder))
}

/// Compiles a gate-level job's circuits, but does not run them yet: gets the seconds they
/// would take and the file of the experiments' metadata. With a key, all that it writes is encrypted with
/// it
pub fn preprocess_circuits(
    executor: &QraceControlExecutor,
    params: &CircuitJobParams,
    job_id: &str,
    results_folder: &Path,
    tuid: Option<String>,
    key: Option<&JobKey>,
) -> Result<(f64, PathBuf), ExecutorError> {
    let native_config = NativeConfig::from_circuit_job_params(
        params.meas_level,
        &params.meas_return,
        params.shots,
    )?;
    let tuid = tuid.unwrap_or_else(generate_tuid);
    create_exp_folder(executor.data_dir(), &tuid)?;
    let logger = ExperimentLogger::new(executor.data_dir(), &tuid)?.with_key(key);
    logger.info(&format!(
        "Preprocessing gate-level job for tuid: {tuid} (not the same as job_id)"
    ));
    let metadata = ExperimentMetadata {
        tuid: tuid.clone(),
        params: params.clone(),
        native_config,
    };
    // the outcome is logged in the experiment's own log, whichever it is
    let compiled = executor
        .compiler()
        .preprocess(params)
        .map_err(ExecutorError::from)
        .and_then(|preprocessed| {
            let file = write_metadata(&metadata, job_id, results_folder, key)?;
            Ok((preprocessed, file))
        });
    match compiled {
        Ok((preprocessed, file)) => {
            let count = preprocessed.experiments.len();
            logger.info(&format!("Compiled {count} circuits."));
            Ok((preprocessed.duration, file))
        }
        Err(error) => {
            logger.error(&format!("\nFailed job: {job_id}, tuid: {tuid}\n{error}"));
            Err(error)
        }
    }
}

/// Writes what the job's run needs in the folder, and gets the path of that file
fn write_metadata(
    metadata: &ExperimentMetadata,
    job_id: &str,
    results_folder: &Path,
    key: Option<&JobKey>,
) -> Result<PathBuf, ExecutorError> {
    let file = get_expt_metadata_file(job_id, results_folder);
    let mut content =
        serde_json::to_vec(metadata).map_err(|error| ExecutorError::Refused(error.to_string()))?;
    if let Some(key) = key {
        content = key.seal_file(JobPart::Preprocessed, &Zeroizing::new(content));
    }
    std::fs::write(&file, content).map_err(|error| ExecutorError::io(&file, error))?;
    Ok(file)
}

/// Runs the preprocessed job's experiments, and gets the path of their results file. It fails if the
/// job is cancelled meanwhile. The key is the one it was preprocessed with, and encrypts the results too
pub fn run_job(
    executor: &QraceControlExecutor,
    job_id: &str,
    inputs_folder: &Path,
    cancellation: &Cancellation,
    key: Option<&JobKey>,
) -> Result<PathBuf, ExecutorError> {
    let preprocessed = get_expt_metadata_file(job_id, inputs_folder);
    let metadata = read_metadata(&preprocessed, key)?;
    let folder = create_exp_folder(executor.data_dir(), &metadata.tuid)?;
    let logger = ExperimentLogger::new(executor.data_dir(), &metadata.tuid)?.with_key(key);
    logger.info(&format!("Starting job: {}", metadata.tuid));
    logger.info(&format!("Running experiments for job id: {job_id}"));

    let saved =
        run_experiments(executor, job_id, &metadata, &logger, cancellation).and_then(|job| {
            let file = write_results(&job, job_id, &folder, key)?;
            remove_preprocessed(&preprocessed)?;
            Ok(file)
        });
    match saved {
        Ok(file) => {
            log_completion(&logger, job_id, &metadata.tuid, &file);
            Ok(file)
        }
        Err(error) => {
            logger.error(&format!("\nFailed job: {job_id}\n{error}"));
            Err(error)
        }
    }
}

/// Reads what the job's preprocessing kept for its run
fn read_metadata(file: &Path, key: Option<&JobKey>) -> Result<ExperimentMetadata, ExecutorError> {
    let refuse = |error: &dyn std::fmt::Display| {
        ExecutorError::Refused(format!("{}: {error}", file.display()))
    };
    let content = std::fs::read(file).map_err(|error| ExecutorError::io(file, error))?;
    let content = match key {
        Some(key) => {
            let opened = key.open_file(JobPart::Preprocessed, &content);
            opened.map_err(|error| refuse(&error))?
        }
        None => content.into(),
    };
    serde_json::from_slice(&content).map_err(|error| refuse(&error))
}

/// Runs the job's experiments, compiled again, and gets the job with their results
fn run_experiments(
    executor: &QraceControlExecutor,
    job_id: &str,
    metadata: &ExperimentMetadata,
    logger: &ExperimentLogger,
    cancellation: &Cancellation,
) -> Result<QuantumJob, ExecutorError> {
    let native_config = &metadata.native_config;
    let experiments = executor.to_circuit_experiments(&metadata.params.circuits, native_config)?;
    let mut results = IndexMap::new();
    for experiment in &experiments {
        if cancellation.is_requested() {
            return Err(ExecutorError::Cancelled);
        }
        let dataset = executor.run_native(experiment, native_config, logger, cancellation);
        // a run that was stopped ends in an error of the control library
        if cancellation.is_requested() {
            return Err(ExecutorError::Cancelled);
        }
        results.insert(experiment.name.clone(), dataset?);
    }
    let device = &executor.runner_config().general_config;
    Ok(QuantumJob {
        job_id: job_id.to_owned(),
        device: device.name.clone(),
        twin_of: device.twin_of.clone(),
        tuid: metadata.tuid.clone(),
        meas_return: native_config.meas_return,
        meas_level: native_config.meas_level,
        readouts: experiments
            .into_iter()
            .map(|experiment| experiment.readout)
            .collect(),
        results,
        shots: native_config.shots,
    })
}

/// Writes the job's results file in the folder, and gets its path
fn write_results(
    job: &QuantumJob,
    job_id: &str,
    folder: &Path,
    key: Option<&JobKey>,
) -> Result<PathBuf, ExecutorError> {
    let file = folder.join(format!("{job_id}.npz"));
    match key {
        Some(key) => save_sealed_job(job, &file, key)?,
        None => save_job(job, &file)?,
    }
    Ok(file)
}

/// Removes the preprocessed job's file, if it is still there
fn remove_preprocessed(file: &Path) -> Result<(), ExecutorError> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(ExecutorError::io(file, error))
        }
        _ => Ok(()),
    }
}

/// Logs where a job's results are, and that it is done
fn log_completion(logger: &ExperimentLogger, job_id: &str, tuid: &str, file: &Path) {
    logger.info(&format!("Stored measurement data at {}", file.display()));
    let name = if job_id.is_empty() {
        "local job"
    } else {
        job_id
    };
    logger.info(&format!("Completed {name} with tuid {tuid}."));
}
