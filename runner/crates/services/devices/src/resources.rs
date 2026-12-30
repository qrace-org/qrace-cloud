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

//! What one device's worker runs on, loaded as it starts

use std::path::Path;
use std::sync::Arc;

use qrace_backend_circuits::{CircuitPool, PoolError};
use qrace_backend_config::device_parameters::{BackendConfig, DeviceCalibration};
use qrace_backend_config::folders::create_device_folders;
use qrace_backend_config::{ConfigError, DeviceSettings};
use qrace_backend_db::{Db, DbError, FileLock, migrate};
use qrace_backend_executor::{
    ExecutorError, ExecutorOptions, QraceControlExecutor, SharedExecutor, share,
};
use qrace_backend_mss::{KeyError, MssClient, PrivateKey, PublicKey};
use qrace_backend_results::{QuantumJob, ResultsError, read_job};

use crate::DevicesError;

/// Reads a job's results file, as postprocessing does
// a function held in a field, so that tests can put their own in its place: `Box`-like
// `dyn Fn` for any such function, in an `Arc` to be cloned to the thread that reads
pub type ResultsReader = Arc<dyn Fn(&Path) -> Result<QuantumJob, ResultsError> + Send + Sync>;

/// What one device runs on
#[derive(Clone)]
pub struct DeviceResources {
    pub settings: DeviceSettings,
    pub db: Db,
    // the `Arc`s: the resources are cloned for each piece of work, and the clones share these
    pub mss: Arc<MssClient>,
    /// the backend config, of its executor where it has one
    pub backend_config: Arc<BackendConfig>,
    /// the heavy worker's only, which runs the jobs on the device
    pub executor: Option<SharedExecutor>,
    pub read_results: ResultsReader,
}

/// Why a worker could not start
#[derive(Debug, thiserror::Error)]
pub enum StartupError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Key(#[from] KeyError),
    #[error(transparent)]
    Devices(#[from] DevicesError),
    #[error(transparent)]
    Executor(#[from] ExecutorError),
    #[error(transparent)]
    Pool(#[from] PoolError),
    #[error("{0}")]
    Other(String),
}

impl DeviceResources {
    /// The file held while the device's quantum executor is in use
    pub fn executor_lock_file(&self) -> std::path::PathBuf {
        self.settings
            .executor_data_dir()
            .join(".quantum-executor.lock")
    }

    /// The device's name
    pub fn name(&self) -> &str {
        &self.settings.default_prefix
    }

    /// Waits for the executor's lock, which processes take for the executor
    pub async fn lock_executor(&self) -> std::io::Result<FileLock> {
        let file = self.executor_lock_file();
        tokio::task::spawn_blocking(move || FileLock::acquire(&file))
            .await
            .map_err(std::io::Error::other)?
    }
}

/// Readies the device's folders and database, and gets its resources, without an executor
pub async fn connect(settings: &DeviceSettings) -> Result<DeviceResources, StartupError> {
    create_device_folders(settings)?;
    let db = connect_db(settings).await?;
    let private_key = load_private_key(settings)?;
    // read though no worker checks a signature, so that a missing key stops it too
    PublicKey::load(&settings.mss_public_key_path)?;
    let backend_config = BackendConfig::from_toml(&settings.config, &settings.calibration_seed)?;
    qrace_backend_executor::check_recipes(&backend_config, settings.calibrator)?;
    Ok(DeviceResources {
        mss: Arc::new(MssClient::from_settings(settings, private_key)),
        backend_config: Arc::new(backend_config),
        executor: None,
        read_results: Arc::new(read_job),
        db,
        settings: settings.clone(),
    })
}

/// Starts the device's executor, which gives the backend config, and gets the calibration
/// it adds its pulses to
pub async fn start_executor(
    device: &mut DeviceResources,
    pool: &CircuitPool,
) -> Result<DeviceCalibration, StartupError> {
    let options = ExecutorOptions::from_settings(&device.settings)?;
    let name = options.backend_config.general_config.name.clone();
    let executor = pool
        .run(move || QraceControlExecutor::new(options))
        .await??;
    device.backend_config = executor.backend_config().clone();
    tracing::info!(
        target: "uvicorn.error",
        "QuantumExecutor initialised for backend '{name}'.'"
    );
    let calibration = DeviceCalibration::from_config(&device.backend_config)?;
    let calibration = executor.add_pulse_calibration(calibration)?;
    device.executor = Some(share(executor));
    Ok(calibration)
}

/// Connects to the device's database, and brings its schema up to date
async fn connect_db(settings: &DeviceSettings) -> Result<Db, StartupError> {
    // as the API may not have yet, under the lock it migrates under
    let lock_file = settings.start_up_lock_file();
    let path = lock_file.clone();
    let _lock = tokio::task::spawn_blocking(move || FileLock::acquire(&path))
        .await
        .map_err(|error| StartupError::Other(error.to_string()))?
        .map_err(|error| StartupError::Other(format!("{}: {error}", lock_file.display())))?;
    let db = Db::connect(&settings.booking_db_url).await?;
    migrate(&db, Some(&settings.default_prefix)).await?;
    Ok(db)
}

/// The key that signs what the device sends MSS
fn load_private_key(settings: &DeviceSettings) -> Result<PrivateKey, KeyError> {
    let password = settings
        .private_key_password
        .as_ref()
        .map(|password| password.expose().as_bytes());
    PrivateKey::load(&settings.private_key_file, password)
}
