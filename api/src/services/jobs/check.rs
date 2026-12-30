// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The check of circuits, before there is a job of them.

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::services::devices::{Asker, DeviceError, Fault, Links, Request};
use crate::services::jobs::error::JobError;

/// What the runner of a device is asked.
#[derive(Serialize)]
struct CheckFile<'a> {
    params: &'a RawValue,
    is_pulse_allowed: bool,
}

/// What it answers.
#[derive(Deserialize)]
struct Faults {
    faults: Vec<Fault>,
}

/// Has a device say what is wrong with circuits, as it does when they are sent to it. There is nothing wrong if it says
/// nothing. `params` is that of a job's file.
///
/// # Errors
///
/// Fails if the device is not available, if its runner is too old to check circuits, or if `params` is not what it is to be.
pub async fn find_faults(
    links: &Links,
    device: &str,
    asker: &Asker,
    params: &RawValue,
    is_pulse_allowed: bool,
) -> Result<Vec<Fault>, JobError> {
    let file = CheckFile {
        params,
        is_pulse_allowed,
    };
    let request = Request::new("POST", "/jobs/check").with_json(&file);
    let answer = links.ask(device, asker, request).await?;
    match answer.read_json::<Faults>().await {
        Ok(answer) => Ok(answer.faults),
        // It was switched off a moment ago.
        Err(DeviceError::Refused { status: 503, .. }) => {
            Err(DeviceError::Unavailable(device.to_owned()).into())
        }
        // It has the path for the job of an id only, which nobody posts to.
        Err(DeviceError::Refused { status: 405, .. }) => Err(DeviceError::TooOld {
            device: device.to_owned(),
            action: "check circuits",
        }
        .into()),
        Err(error) => Err(error.into()),
    }
}
