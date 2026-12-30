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

//! What each device served runs on, and its start

use std::io;
use std::sync::Arc;

use qrace_backend_access::clients::{self, ClientsError};
use qrace_backend_config::device_parameters::BackendConfig;
use qrace_backend_config::folders::{create_device_folders, wake_workers};
use qrace_backend_config::{ConfigError, DeviceSettings};
use qrace_backend_db::{Db, DbError, FileLock, migrate};
use qrace_backend_jobs::JobsStore;
use qrace_backend_mss::{KeyError, MssClient, PrivateKey, PublicKey};

/// Why a device could not be started
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Key(#[from] KeyError),
    #[error(transparent)]
    Clients(#[from] ClientsError),
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
}

/// A device that the API serves, and what it serves it with
pub(crate) struct Device {
    pub settings: DeviceSettings,
    pub db: Db,
    pub jobs: JobsStore,
    pub mss: MssClient,
    // an `Arc`, as the threads that read uploaded circuits hold the config too
    pub backend_config: Arc<BackendConfig>,
    pub mss_public_key: PublicKey,
}

impl Device {
    /// The device's name, which its rows are kept under
    pub fn name(&self) -> &str {
        &self.settings.default_prefix
    }

    /// Wakes the device's heavy worker, as there may be work for it
    pub fn wake_heavy_worker(&self) {
        wake_workers(&self.settings, "heavy");
    }

    /// Readies the device's folders, database and keys, restarts its recalibration, and
    /// makes the schedules of its recipes follow its config
    pub async fn start(settings: DeviceSettings) -> Result<Self, StartError> {
        create_device_folders(&settings)?;
        if let Some(file) = &settings.clients_file {
            clients::read_all(file)?;
        }
        // one API at a time, as starting a device migrates its database and restarts its
        // recalibration; the lock is held until `_lock` leaves scope, at the end
        let _lock = lock_start_up(&settings).await?;
        let db = Db::connect(&settings.booking_db_url).await?;
        migrate(&db, Some(&settings.default_prefix)).await?;
        let private_key = load_private_key(&settings)?;
        let backend_config =
            BackendConfig::from_toml(&settings.config, &settings.calibration_seed)?;
        qrace_backend_executor::check_recipes(&backend_config, settings.calibrator)?;
        let device = Self {
            jobs: JobsStore::new(db.clone(), &settings.default_prefix),
            mss: MssClient::from_settings(&settings, private_key),
            mss_public_key: PublicKey::load(&settings.mss_public_key_path)?,
            backend_config: Arc::new(backend_config),
            db,
            settings,
        };
        device.schedule_recalibrations().await?;
        Ok(device)
    }

    /// Restarts the device's recalibration, and makes its recipes' schedules follow its
    /// config
    async fn schedule_recalibrations(&self) -> Result<(), DbError> {
        qrace_backend_recalibration::restart(&self.db, &self.settings).await?;
        let recipes = &self.backend_config.recipes;
        qrace_backend_recalibration::sync_recipes(&self.db, &self.settings, recipes).await
    }
}

/// Takes the device's start-up lock, waiting for whoever holds it
async fn lock_start_up(settings: &DeviceSettings) -> Result<FileLock, StartError> {
    let lock_file = settings.start_up_lock_file();
    // waited for on a blocking thread: on the runtime's, the waiters could take every
    // thread, leaving none for the holder to finish on
    let path = lock_file.clone();
    let joined = tokio::task::spawn_blocking(move || FileLock::acquire(&path)).await;
    // the outer error is the thread's, the inner one the lock's
    let lock = match joined {
        Ok(lock) => lock,
        Err(error) => Err(io::Error::other(error)),
    };
    lock.map_err(|error| StartError::Io(lock_file.display().to_string(), error))
}

/// The key that signs what the device sends MSS
fn load_private_key(settings: &DeviceSettings) -> Result<PrivateKey, KeyError> {
    let password = settings
        .private_key_password
        .as_ref()
        .map(|password| password.expose().as_bytes());
    PrivateKey::load(&settings.private_key_file, password)
}
