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
//! What a caller in C is told when something is wrong.

use std::ffi::{CStr, CString, c_char};
use std::ptr;

use qrace_cloud_ffi::*;

fn read_message() -> String {
    // SAFETY: it is never null, and lives until the next call.
    let message = unsafe { CStr::from_ptr(qrace_cloud_last_error_message()) };
    message.to_str().unwrap().to_owned()
}

#[test]
fn what_cannot_be_used_is_refused_and_gives_nothing() {
    let url = c"http://127.0.0.1:9";
    let mut client = ptr::null_mut();
    // SAFETY: the texts end at a zero byte, and the results can be written to.
    unsafe {
        assert_eq!(
            qrace_cloud_connect(ptr::null(), ptr::null(), &mut client),
            QraceCloudStatus::QRACE_CLOUD_INVALID_INPUT
        );
        assert_eq!(read_message(), "'url' is null");
        assert_eq!(
            qrace_cloud_connect(url.as_ptr(), ptr::null(), ptr::null_mut()),
            QraceCloudStatus::QRACE_CLOUD_INVALID_INPUT
        );
        assert_eq!(
            qrace_cloud_connect(url.as_ptr(), ptr::null(), &mut client),
            QraceCloudStatus::QRACE_CLOUD_OK
        );
        let mut answer: *mut c_char = ptr::dangling_mut();
        for (operation, arguments, status, reason) in [
            (
                c"get_me",
                c"{",
                QraceCloudStatus::QRACE_CLOUD_INVALID_INPUT,
                "is no JSON",
            ),
            (
                c"get_you",
                c"{}",
                QraceCloudStatus::QRACE_CLOUD_INVALID_INPUT,
                "no operation",
            ),
            (
                c"get_me",
                c"{}",
                QraceCloudStatus::QRACE_CLOUD_UNAVAILABLE,
                "cannot be reached",
            ),
        ] {
            assert_eq!(
                qrace_cloud_call(client, operation.as_ptr(), arguments.as_ptr(), &mut answer),
                status
            );
            assert!(answer.is_null());
            assert!(read_message().contains(reason), "{}", read_message());
        }
        qrace_cloud_client_free(client);
        qrace_cloud_client_free(ptr::null_mut());
    }
}

#[test]
fn a_cloud_that_cannot_start_says_why() {
    let folder = tempfile::tempdir().unwrap();
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = taken.local_addr().unwrap();
    let folder = folder.path().display();
    let config = format!(
        "server = {{ url = \"http://{address}\", address = \"{address}\", folder = \"{folder}\" }}\n\
         database.url = \"sqlite://{folder}/cloud.db\"\n"
    );
    for (config, status, reason) in [
        (
            "port = 1".to_owned(),
            QraceCloudStatus::QRACE_CLOUD_INVALID_INPUT,
            "port",
        ),
        (
            config,
            QraceCloudStatus::QRACE_CLOUD_UNAVAILABLE,
            "cannot serve on",
        ),
    ] {
        let config = CString::new(config).unwrap();
        let mut server = ptr::null_mut();
        // SAFETY: the text ends at a zero byte, and the result can be written to.
        let started = unsafe { qrace_cloud_server_start(config.as_ptr(), &mut server) };
        assert_eq!(started, status, "{}", read_message());
        assert!(server.is_null());
        assert!(read_message().contains(reason), "{}", read_message());
    }
}

#[test]
fn the_operations_are_listed() {
    let mut operations = ptr::null_mut();
    // SAFETY: the result can be written to, and is freed once.
    let text = unsafe {
        let listed = qrace_cloud_list_operations(&mut operations);
        assert_eq!(listed, QraceCloudStatus::QRACE_CLOUD_OK);
        let text = CStr::from_ptr(operations).to_str().unwrap().to_owned();
        qrace_cloud_free_string(operations);
        text
    };

    let operations: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    let data = operations
        .iter()
        .find(|one| one["name"] == "get_data")
        .unwrap();
    assert_eq!(data["takes"], serde_json::json!(["id"]));
    assert_eq!(data["gives"], "file");
}
