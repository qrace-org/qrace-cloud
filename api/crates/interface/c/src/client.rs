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
//! A client that asks a cloud.

use std::ffi::c_char;
use std::path::Path;

use qrace_cloud_client::{Client, list_operations};
use serde_json::Value;

use crate::error::{Failure, QraceCloudStatus, run};
use crate::memory::{free, get, get_optional_text, get_text, put, put_text};

/// A program's way to a cloud, with the token of one user. Several threads may use one.
pub struct QraceCloudClient {
    client: Client,
}

/// Makes ready to ask the cloud at an address, such as `https://cloud.example.com`. Nothing is asked yet.
///
/// The address may be without `https` on this machine only, as anyone on the way could read the token. `token` may be
/// null: without one, a cloud can be asked little. Free the client with `qrace_cloud_client_free`.
///
/// # Safety
///
/// `url` and `token` are null or zero-terminated strings, and `client` is null or can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_connect(
    url: *const c_char,
    token: *const c_char,
    client: *mut *mut QraceCloudClient,
) -> QraceCloudStatus {
    let make = || {
        // SAFETY: as the caller guarantees.
        let url = unsafe { get_text(url, "url") }?;
        // SAFETY: as the caller guarantees.
        let token = unsafe { get_optional_text(token, "token") }?;
        let client = Client::connect(url, token)?;
        Ok(QraceCloudClient { client })
    };
    // SAFETY: as the caller guarantees.
    unsafe { put(client, "client", make) }
}

/// Asks for an operation by its name, such as `list_devices`, and gives what the cloud answers.
///
/// `arguments` is a JSON object with the arguments by name, or null for none. `answer` is the text of JSON: `null` if the
/// cloud only says that it is done. Free it with `qrace_cloud_free_string`.
///
/// # Safety
///
/// `client` is null or a live client, `operation` and `arguments` are null or zero-terminated strings, and `answer` is
/// null or can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_call(
    client: *const QraceCloudClient,
    operation: *const c_char,
    arguments: *const c_char,
    answer: *mut *mut c_char,
) -> QraceCloudStatus {
    let make = || {
        // SAFETY: as the caller guarantees.
        let client = unsafe { get(client, "client") }?;
        // SAFETY: as the caller guarantees.
        let operation = unsafe { get_text(operation, "operation") }?;
        // SAFETY: as the caller guarantees.
        let arguments = unsafe { get_arguments(arguments) }?;
        Ok(client.client.call_json(operation, &arguments)?)
    };
    // SAFETY: as the caller guarantees.
    unsafe { put_text(answer, "answer", make) }
}

/// Asks for an operation as `qrace_cloud_call` does, and writes what the cloud gives into a file, such as all that a job
/// measured, with `get_data`. If it fails, no file is left.
///
/// # Safety
///
/// `client` is null or a live client, and `operation`, `arguments` and `file` are null or zero-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_download(
    client: *const QraceCloudClient,
    operation: *const c_char,
    arguments: *const c_char,
    file: *const c_char,
) -> QraceCloudStatus {
    run(|| {
        // SAFETY: as the caller guarantees.
        let client = unsafe { get(client, "client") }?;
        // SAFETY: as the caller guarantees.
        let operation = unsafe { get_text(operation, "operation") }?;
        // SAFETY: as the caller guarantees.
        let arguments = unsafe { get_arguments(arguments) }?;
        // SAFETY: as the caller guarantees.
        let file = unsafe { get_text(file, "file") }?;
        Ok((client.client).download(operation, &arguments, Path::new(file))?)
    })
}

/// Lists the operations that a cloud can be asked for, as a JSON array of objects: the `name` of each, what it `does`, the
/// names of the arguments that it `takes`, and whether it `gives` `nothing`, a `value` or a `file`. Free it with
/// `qrace_cloud_free_string`.
///
/// # Safety
///
/// `operations` is null or can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_list_operations(
    operations: *mut *mut c_char,
) -> QraceCloudStatus {
    let make = || {
        serde_json::to_string(&list_operations())
            .map_err(|error| Failure::internal(error.to_string()))
    };
    // SAFETY: as the caller guarantees.
    unsafe { put_text(operations, "operations", make) }
}

/// Frees a client. Null is ignored.
///
/// # Safety
///
/// `client` is null, or a client that is not freed yet and that no other thread uses.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_client_free(client: *mut QraceCloudClient) {
    // SAFETY: as the caller guarantees.
    unsafe { free(client) }
}

/// Reads the arguments of an operation, of which there may be none.
///
/// # Safety
///
/// `arguments` is null or a zero-terminated string.
unsafe fn get_arguments(arguments: *const c_char) -> Result<Value, Failure> {
    // SAFETY: as the caller guarantees.
    match unsafe { get_optional_text(arguments, "arguments") }? {
        None => Ok(Value::Null),
        Some(text) => serde_json::from_str(text)
            .map_err(|error| Failure::invalid(format!("'arguments' is no JSON: {error}"))),
    }
}
