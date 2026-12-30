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

//! The backend's side of the Main Service Server: the keys that sign and
//! check what passes between them, and the events sent over a websocket
//!
//! Everything is as the Python backend does it, so that MSS cannot tell the two apart.

mod client;
mod events;
pub mod kept;
pub mod keys;
mod proxy;

pub use client::{MssClient, MssClientOptions, MssError};
pub use events::{DeviceEvent, Event, EventData, SwitchData, send_kept_mss_events, send_mss_event};
pub use keys::{KeyError, PrivateKey, PublicKey};
pub use proxy::Proxies;
pub use tokio_tungstenite::tungstenite::{Error as WsError, Message};
