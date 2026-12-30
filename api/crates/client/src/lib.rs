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
//! Asks a cloud for all that its API does.
//!
//! A [`Client`] has a token, and calls the operations of the API by their names in its OpenAPI description, such as
//! `list_devices`. [`list_operations`] says which there are, and what each takes.
//!
//! ```no_run
//! use qrace_cloud_client::Client;
//! use serde_json::json;
//!
//! let client = Client::connect("https://cloud.example.com", Some("qrace_…"))?;
//! let device = client.call("get_device", &json!({"name": "loke"}))?;
//! println!("{}", device["is_online"]);
//! # Ok::<(), qrace_cloud_client::ClientError>(())
//! ```

mod client;
mod error;
mod operations;

pub use client::Client;
pub use error::{ClientError, ErrorKind};
pub use operations::{Gives, Operation, list_operations};
