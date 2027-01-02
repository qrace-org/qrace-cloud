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

//! The devices of a cloud.
//!
//! The runner of a device opens two kinds of WebSockets to a cloud, each signed with the device's own key. On the one it
//! sends events, which say what the device is and how its jobs go. The other is the device's link: on it the cloud sends
//! requests, which the runner answers as if they had come over HTTP. So a laboratory opens no port.

mod error;
mod fault;
mod handshakes;
mod keys;
mod links;
mod properties;
mod registrations;
mod store;

pub use error::{DeviceError, make_line};
pub use fault::Fault;
pub use handshakes::Handshakes;
pub use keys::{CloudKey, DeviceKey, KeyError};
pub use links::{Answer, Asker, Links, Request, RunnerKey};
pub use properties::{
    CalibratedCoupler, CalibratedPart, CalibratedValue, Calibration, FoundValue, Properties,
    PulseLimits,
};
pub use registrations::{Registration, RegistrationToken};
pub use store::{Device, Devices};
