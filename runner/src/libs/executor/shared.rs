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

//! The executor as a heavy worker shares it between its jobs and recalibrations, which tests
//! put a stand-in for

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::libs::calibrator::{Cancellation, Update};
use crate::libs::circuits::CircuitJobParams;
use crate::libs::config::device_parameters::{DeviceCalibration, RunnerConfig};
use crate::libs::crypto::JobKey;
use crate::libs::executor::{
    ExecutorError, QraceControlExecutor, create_experiment_folder, preprocess_circuits, run_job,
};

/// A device's quantum executor. Its calls block, and those that compile circuits need the
/// stack of a [`CircuitPool`](crate::libs::circuits::CircuitPool) thread.
pub trait Executor: Send {
    /// The device's runner config, with its calibration
    fn runner_config(&self) -> Arc<RunnerConfig>;

    /// The TUID and folder of a new job's experiments
    fn create_experiment_folder(&self) -> Result<(String, PathBuf), ExecutorError>;

    /// Compiles the job's circuits, keeping what its run needs in the folder, and gets the
    /// seconds they would take. With a key, all that it writes is encrypted with it
    fn preprocess(
        &self,
        params: &CircuitJobParams,
        job_id: &str,
        results_folder: &Path,
        tuid: String,
        key: Option<&JobKey>,
    ) -> Result<f64, ExecutorError>;

    /// Runs the preprocessed job, and gets the path of its results file. One that is cancelled meanwhile
    /// fails. The key is the one it was preprocessed with, and encrypts the results too
    fn run(
        &self,
        job_id: &str,
        inputs_folder: &Path,
        cancellation: &Cancellation,
        key: Option<&JobKey>,
    ) -> Result<PathBuf, ExecutorError>;

    /// Recalibrates with a recipe's nodes, or every node without one, and gets the device's
    /// new calibration, or none if nothing recalibrates it. It keeps nothing:
    /// [`Executor::keep_calibration`] does. `on_progress` is told how the nodes go as they run
    fn recalibrate(
        &mut self,
        recipe_nodes: Option<&[String]>,
        cancellation: &Cancellation,
        on_progress: &mut dyn FnMut(Update),
    ) -> Result<Option<DeviceCalibration>, ExecutorError>;

    /// Keeps a new calibration, as one that the recalibration found
    fn keep_calibration(&mut self, calibration: &DeviceCalibration) -> Result<(), ExecutorError>;

    /// Adds to the calibration what pulse-level jobs need of the device
    fn add_pulse_calibration(
        &self,
        calibration: DeviceCalibration,
    ) -> Result<DeviceCalibration, ExecutorError>;

    /// Frees what the executor holds
    fn close(&mut self) {}
}

impl Executor for QraceControlExecutor {
    fn runner_config(&self) -> Arc<RunnerConfig> {
        QraceControlExecutor::runner_config(self).clone()
    }

    fn create_experiment_folder(&self) -> Result<(String, PathBuf), ExecutorError> {
        create_experiment_folder(self.data_dir())
    }

    fn preprocess(
        &self,
        params: &CircuitJobParams,
        job_id: &str,
        results_folder: &Path,
        tuid: String,
        key: Option<&JobKey>,
    ) -> Result<f64, ExecutorError> {
        let (duration, _) =
            preprocess_circuits(self, params, job_id, results_folder, Some(tuid), key)?;
        Ok(duration)
    }

    fn run(
        &self,
        job_id: &str,
        inputs_folder: &Path,
        cancellation: &Cancellation,
        key: Option<&JobKey>,
    ) -> Result<PathBuf, ExecutorError> {
        run_job(self, job_id, inputs_folder, cancellation, key)
    }

    fn recalibrate(
        &mut self,
        recipe_nodes: Option<&[String]>,
        cancellation: &Cancellation,
        on_progress: &mut dyn FnMut(Update),
    ) -> Result<Option<DeviceCalibration>, ExecutorError> {
        QraceControlExecutor::recalibrate(self, recipe_nodes, cancellation, on_progress)
    }

    fn keep_calibration(&mut self, calibration: &DeviceCalibration) -> Result<(), ExecutorError> {
        QraceControlExecutor::keep_calibration(self, calibration)
    }

    fn add_pulse_calibration(
        &self,
        calibration: DeviceCalibration,
    ) -> Result<DeviceCalibration, ExecutorError> {
        QraceControlExecutor::add_pulse_calibration(self, calibration)
    }

    fn close(&mut self) {
        QraceControlExecutor::close(self);
    }
}

/// An executor that the circuit threads take in turn
// `Arc` for the threads to share it, `Mutex` for one at a time to use it, and `Box<dyn>` so
// that it may be any executor, such as a test's stand-in
pub type SharedExecutor = Arc<Mutex<Box<dyn Executor>>>;

/// Makes the executor one that threads share
// `'static`: the executor borrows nothing, as the threads may outlive whoever made it
pub fn share(executor: impl Executor + 'static) -> SharedExecutor {
    Arc::new(Mutex::new(Box::new(executor)))
}
