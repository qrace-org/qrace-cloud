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
//! A cloud that a program starts and stops.

use std::ffi::{CString, c_char};
use std::ptr;
use std::sync::{Mutex, PoisonError};

use qrace_cloud::blocking::{CloudServer, create_token};
use qrace_cloud::{Config, TokenScope};

use crate::error::{Failure, QraceCloudStatus, run};
use crate::memory::{free, get, get_text, put, put_text};

/// A cloud that is served on threads of its own until it is stopped.
pub struct QraceCloudServer {
    url: CString,
    /// None once it is stopped, which dropping it does.
    running: Mutex<Option<CloudServer>>,
}

/// Starts a cloud, which is served until `qrace_cloud_server_stop`. Free it with `qrace_cloud_server_free`.
///
/// `config` is the text of a configuration file, in TOML. See docs/configuration.md. It writes no log: run the program
/// `qrace cloud start` for a cloud that is to stay.
///
/// # Safety
///
/// `config` is null or a zero-terminated string, and `server` is null or can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_server_start(
    config: *const c_char,
    server: *mut *mut QraceCloudServer,
) -> QraceCloudStatus {
    let make = || {
        // SAFETY: as the caller guarantees.
        let config = Config::parse(unsafe { get_text(config, "config") }?)?;
        let url = CString::new(config.server.url.as_str().trim_end_matches('/'))
            .map_err(|_| Failure::invalid("server.url holds a zero byte"))?;
        let running = Mutex::new(Some(CloudServer::start(config)?));
        Ok(QraceCloudServer { url, running })
    };
    // SAFETY: as the caller guarantees.
    unsafe { put(server, "server", make) }
}

/// The address of a cloud, as its configuration has it. The library owns it: do not free it. It is valid until the cloud is
/// freed.
///
/// # Safety
///
/// `server` is null or a live cloud, and `url` is null or can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_server_get_url(
    server: *const QraceCloudServer,
    url: *mut *const c_char,
) -> QraceCloudStatus {
    run(|| {
        if url.is_null() {
            return Err(Failure::invalid("'url' is null"));
        }
        // SAFETY: `url` is not null, and the caller guarantees it can be written to.
        unsafe { url.write(ptr::null()) };
        // SAFETY: as the caller guarantees.
        let server = unsafe { get(server, "server") }?;
        // SAFETY: as above.
        unsafe { url.write(server.url.as_ptr()) };
        Ok(())
    })
}

/// Stops a cloud, and returns once it has answered what it has begun, after 10 seconds at most. One that is stopped stays so.
///
/// # Safety
///
/// `server` is null or a live cloud.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_server_stop(
    server: *const QraceCloudServer,
) -> QraceCloudStatus {
    run(|| {
        // SAFETY: as the caller guarantees.
        let server = unsafe { get(server, "server") }?;
        let mut running = server
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *running = None;
        Ok(())
    })
}

/// Frees a cloud, which stops it as `qrace_cloud_server_stop` does. Null is ignored.
///
/// # Safety
///
/// `server` is null, or a cloud that is not freed yet and that no other thread uses.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_server_free(server: *mut QraceCloudServer) {
    // SAFETY: as the caller guarantees.
    unsafe { free(server) }
}

/// Makes a token of a user, for whoever runs a cloud and needs no login. The cloud may be running, or not.
///
/// `config` is the text of the cloud's configuration, `email` that of the user, who is created if there is none, and `days`
/// how long the token lives. The token runs jobs in the project that is the user's alone; if `is_for_everything`, it does
/// all that the user may instead. Free it with `qrace_cloud_free_string`.
///
/// # Safety
///
/// `config` and `email` are null or zero-terminated strings, and `token` is null or can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_create_token(
    config: *const c_char,
    email: *const c_char,
    is_for_everything: bool,
    days: u32,
    token: *mut *mut c_char,
) -> QraceCloudStatus {
    let make = || {
        // SAFETY: as the caller guarantees.
        let config = Config::parse(unsafe { get_text(config, "config") }?)?;
        // SAFETY: as the caller guarantees.
        let email = unsafe { get_text(email, "email") }?;
        let scope = match is_for_everything {
            true => TokenScope::Everything,
            false => TokenScope::OwnProject,
        };
        Ok(create_token(&config, email, scope, days)?)
    };
    // SAFETY: as the caller guarantees.
    unsafe { put_text(token, "token", make) }
}
