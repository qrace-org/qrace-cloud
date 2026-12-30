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

//! Shares quantum devices over the internet.
//!
//! Runners connect to a cloud and offer their devices; people sign in to it and send them jobs. [`Cloud`] is all of it,
//! started from a [`Config`]. [`blocking`] is it for a program that is not asynchronous, and [`program`] the command line.

pub mod blocking;
pub mod libs;
pub mod program;
pub mod services;

mod addresses;
mod config;
mod error;
mod http;
mod limiter;
mod operator;

pub use config::{Accounts, Config, ConfigError, Database, Limits, Server};
pub use http::{API_PATH, Cloud, StartError, write_openapi};
pub use operator::{TokenError, TokenScope, create_token};
