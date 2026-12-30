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

//! The REST API of the runner, for its cloud and for the clients with keys of their own

mod checks;
mod device;
mod link;
mod middleware;
mod openapi;
mod reply;
mod request;
mod router;
mod routes;
mod server;

pub use device::StartError;
pub(crate) use device::load_private_key;
pub use link::Link;
pub use server::{ACCESS_LOG, Api, CLIENTS_LOG, LINK_LOG, ServeError, ServeOptions, serve};
