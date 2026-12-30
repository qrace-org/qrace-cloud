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
//! The C ABI of qrace-cloud: a cloud that a program starts, and a client that asks one.
//!
//! A cloud and a client are handles, which their caller frees. Every function returns a status, and the last error's
//! message is read apart; the library frees what it allocates, and calls no function of the caller's; no panic crosses.

// Rust for a reader new to it: `unsafe` marks what the compiler cannot check, here the C caller's pointers,
// and each use says in a `SAFETY:` comment why it holds. `#[unsafe(no_mangle)]` keeps a function's name, so that C
// finds it.

mod client;
mod error;
mod memory;
mod server;

pub use client::*;
pub use error::*;
pub use memory::qrace_cloud_free_string;
pub use server::*;

use std::ffi::{CStr, c_char};

const VERSION: &CStr =
    match CStr::from_bytes_with_nul(concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes()) {
        Ok(version) => version,
        Err(_) => panic!("a version has no zero byte"),
    };

/// The version of the library. The library owns it: do not free it.
#[unsafe(no_mangle)]
pub extern "C" fn qrace_cloud_get_version() -> *const c_char {
    VERSION.as_ptr()
}
