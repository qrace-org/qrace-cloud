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

//! Notifying systemd; NOTIFY_SOCKET and WATCHDOG_USEC are read from the environment, which a
//! test cannot set, so qrace-runner's tests run `qrace-runner worker` with them

use std::os::unix::net::UnixDatagram;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use qrace_runner::libs::scheduler::WorkerDeadline;
use qrace_runner::libs::supervisor::systemd::{
    keep_watchdog_fed_while_on_time, notify_socket, watchdog_of,
};

/// A socket such as systemd's, its folder and its address
fn socket() -> (tempfile::TempDir, String, UnixDatagram) {
    let folder = tempfile::tempdir().unwrap();
    let address = folder.path().join("notify").display().to_string();
    let receiver = UnixDatagram::bind(&address).unwrap();
    receiver
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    (folder, address, receiver)
}

/// The next datagram, if one arrives in time
fn received(receiver: &UnixDatagram) -> Option<Vec<u8>> {
    let mut buffer = [0; 64];
    let length = receiver.recv(&mut buffer).ok()?;
    Some(buffer[..length].to_vec())
}

#[test]
fn systemd_is_told_on_its_notify_socket() {
    let (_folder, address, receiver) = socket();

    notify_socket(&address, "WATCHDOG=1");

    assert_eq!(received(&receiver).unwrap(), b"WATCHDOG=1");
}

/// A notification sent while systemd has left the ones before unread, more than Linux's 10
/// or macOS's buffer hold, is dropped rather than waited on
#[test]
fn a_notification_systemd_has_no_room_for_is_dropped() {
    let (_folder, address, receiver) = socket();

    let sender = std::thread::spawn(move || {
        for _ in 0..1000 {
            notify_socket(&address, "WATCHDOG=1");
        }
    });
    sender.join().unwrap();

    assert_eq!(received(&receiver).unwrap(), b"WATCHDOG=1");
}

#[test]
fn the_watchdog_is_this_processs_when_systemd_set_it_for_it() {
    for (microseconds, pid, expected) in [
        (Some("60000000"), None, Some(60.0)),
        (Some("60000000"), Some("42"), Some(60.0)),
        (Some("60000000"), Some("1"), None),
        (None, None, None),
    ] {
        assert_eq!(watchdog_of(microseconds, pid, 42), expected);
    }
}

/// So that systemd restarts a worker stuck past its deadline
#[test]
fn the_watchdog_is_fed_only_while_the_worker_is_on_time() {
    let deadline = WorkerDeadline::new();
    deadline.set_in(0.5);
    let fed = Arc::new(Mutex::new(0));
    let count = fed.clone();
    let feeder = std::thread::spawn(move || {
        keep_watchdog_fed_while_on_time(
            move || deadline.seconds_left() > 0.0,
            Duration::from_millis(100),
            |message| {
                assert_eq!(message, "WATCHDOG=1");
                *count.lock().unwrap() += 1;
            },
        );
    });

    // ends once the deadline has passed
    feeder.join().unwrap();

    let fed = *fed.lock().unwrap();
    assert!((3..=6).contains(&fed), "{fed}");
}
