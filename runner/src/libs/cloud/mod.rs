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

//! The runner's side of its cloud: the registration, the keys that sign and check what passes between them,
//! and the events sent over a websocket

mod client;
mod events;
pub mod kept;
pub mod keys;
mod proxy;
pub mod registration;

pub use client::{CloudClient, CloudClientOptions, CloudError};
pub use events::{DeviceEvent, Event, EventData, SwitchData, send_event, send_kept_events};
pub use keys::{KeyError, PrivateKey, PublicKey};
pub use proxy::Proxies;
pub use tokio_tungstenite::tungstenite::{Error as WsError, Message};
