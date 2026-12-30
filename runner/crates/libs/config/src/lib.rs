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

//! The settings and config files of the runner, read as the Python backend
//! reads them: the same names, precedence, defaults and refusals.

pub mod datetime;
pub mod device_parameters;
pub mod dotenv;
mod error;
pub mod folders;
pub mod hardware;
pub mod instruments;
mod lax;
pub mod pyjson;
pub mod pyrepr;
pub mod pytoml;
mod settings;

pub use error::{ConfigError, ErrorDetail, Loc, ValidationError};
pub use folders::create_device_folders;
pub use settings::{
    Calibrator, DeviceSettings, Devices, Environment, Secret, SettingsContext, check_cloud_url,
    read_device_settings,
};
