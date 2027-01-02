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

use crate::libs::cloud::{CloudClient, KeyError, PrivateKey, PublicKey};
use crate::libs::config::device_parameters::RunnerConfig;
use crate::libs::config::folders::{create_device_folders, wake_workers};
use crate::libs::config::{ConfigError, DeviceSettings};
use crate::libs::crypto::KeyPair;
use crate::libs::db::{Db, DbError, FileLock, migrate};
use crate::libs::executor;
use crate::services::access::clients::{self, ClientsError};
use crate::services::jobs::JobsStore;
use crate::services::recalibration;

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
    /// none for a device that no cloud shares
    pub cloud: Option<Cloud>,
    // an `Arc`, as the threads that read uploaded circuits hold the config too
    pub runner_config: Arc<RunnerConfig>,
    /// what opens the keys of jobs of encrypted projects, without which it takes none of these
    pub job_keys: Option<KeyPair>,
}

/// The cloud of a device
pub(crate) struct Cloud {
    pub client: CloudClient,
    /// which its signatures are checked with
    pub public_key: PublicKey,
}

impl Device {
    /// The client of its cloud, if it has one
    pub fn cloud_client(&self) -> Option<&CloudClient> {
        self.cloud.as_ref().map(|cloud| &cloud.client)
    }

    /// The device's name, which its rows are kept under
    pub fn name(&self) -> &str {
        &self.settings.default_prefix
    }

    /// The public key that the keys of jobs are encrypted for, if it has one
    pub fn public_key(&self) -> Option<&str> {
        self.job_keys.as_ref().map(KeyPair::public)
    }

    /// Wakes the device's heavy worker, as there may be work for it
    pub fn wake_heavy_worker(&self) {
        wake_workers(&self.settings, "heavy");
    }

    /// Wakes the light workers, as there may be results to work out
    pub fn wake_light_workers(&self) {
        wake_workers(&self.settings, "light");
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
        let runner_config = RunnerConfig::from_toml(&settings.config, &settings.calibration_seed)?;
        executor::check_recipes(&runner_config, settings.calibrator)?;
        let device = Self {
            jobs: JobsStore::new(db.clone(), &settings.default_prefix),
            cloud: Cloud::from_settings(&settings, private_key)?,
            runner_config: Arc::new(runner_config),
            job_keys: None,
            db,
            settings,
        };
        device.schedule_recalibrations().await?;
        Ok(device)
    }

    /// Restarts the device's recalibration, and makes its recipes' schedules follow its
    /// config
    async fn schedule_recalibrations(&self) -> Result<(), DbError> {
        recalibration::restart(&self.db, &self.settings).await?;
        let recipes = &self.runner_config.recipes;
        recalibration::sync_recipes(&self.db, &self.settings, recipes).await
    }
}

impl Cloud {
    /// The cloud that the settings name, if they do
    fn from_settings(
        settings: &DeviceSettings,
        private_key: PrivateKey,
    ) -> Result<Option<Self>, KeyError> {
        let Some(client) = CloudClient::from_settings(settings, private_key) else {
            return Ok(None);
        };
        let public_key = PublicKey::load(&settings.cloud_public_key_path)?;
        Ok(Some(Self { client, public_key }))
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

/// The key that signs what the device sends the cloud
pub(crate) fn load_private_key(settings: &DeviceSettings) -> Result<PrivateKey, KeyError> {
    let password = settings
        .private_key_password
        .as_ref()
        .map(|password| password.expose().as_bytes());
    PrivateKey::load(&settings.private_key_file, password)
}
