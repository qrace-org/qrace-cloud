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

//! The devices: what each publishes of itself, whether it is switched off, and what a worker
//! runs one with

pub mod parameters;
pub mod resources;
pub mod switch;

pub use parameters::DeviceParameters;
use qrace_backend_config::ConfigError;
use qrace_backend_db::DbError;
pub use resources::{DeviceResources, ResultsReader, StartupError};

/// Why a device's parameters could not be read or published
#[derive(Debug, thiserror::Error)]
pub enum DevicesError {
    /// the device has published nothing yet
    #[error("'{0}' not found")]
    NotFound(String),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
