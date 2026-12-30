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

//! What a worker loads its devices with as it starts

use crate::libs::circuits::CircuitPool;
use crate::libs::config::DeviceSettings;
use crate::services::devices::{DeviceResources, StartupError, parameters, resources};
use crate::services::jobs::upkeep;
use crate::services::recalibration;

/// Loads what a worker runs the device's work with; a heavy worker also gets the executor,
/// fails what recalibrations a worker before left started, sends jobs that the Python
/// runner preprocessed back to preprocessing, and publishes the device
pub async fn load(
    settings: &DeviceSettings,
    should_load_executor: bool,
    pool: &CircuitPool,
) -> Result<DeviceResources, StartupError> {
    let mut device = resources::connect(settings).await?;
    if !should_load_executor {
        return Ok(device);
    }
    // a heavy worker alone recalibrates, so one starting finds any left by the last
    recalibration::fail_abandoned(&device).await?;
    let calibration = resources::start_executor(&mut device, pool).await?;
    upkeep::requeue_without_metadata(&device).await?;
    parameters::publish(
        &device.db,
        device.cloud.as_deref(),
        settings,
        &device.runner_config,
        &calibration,
    )
    .await?;
    Ok(device)
}
