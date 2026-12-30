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

//! Waking the workers

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use qrace_runner::libs::scheduler::wakeups::WakeUpListener;
use tokio::sync::Notify;

/// Sends each listener of the kind a wake-up, as `qrace_runner::libs::config::folders::wake_workers` does
fn wake(folder: &Path, kind: &str) {
    let sender = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with(&format!("{kind}-")) {
            let port: u16 = std::fs::read_to_string(&path).unwrap().parse().unwrap();
            sender.send_to(&[], ("127.0.0.1", port)).unwrap();
        }
    }
}

/// How long the listener waited, given this long at most
async fn waited(listener: &WakeUpListener, timeout: Duration) -> Duration {
    let started = Instant::now();
    listener.wait(timeout, &Notify::new()).await;
    started.elapsed()
}

/// The names of the folder's files, sorted
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn wake_up_ends_the_wait_of_its_kind() {
    let folder = tempfile::tempdir().unwrap();
    let listener = WakeUpListener::new([folder.path()], &["heavy"]).unwrap();

    wake(folder.path(), "heavy");

    assert!(waited(&listener, Duration::from_secs(10)).await < Duration::from_secs(5));
}

#[tokio::test]
async fn wake_up_of_another_kind_leaves_the_wait() {
    let folder = tempfile::tempdir().unwrap();
    let listener = WakeUpListener::new([folder.path()], &["heavy"]).unwrap();

    wake(folder.path(), "light");

    let timeout = Duration::from_millis(500);
    assert!(waited(&listener, timeout).await >= timeout);
}

#[tokio::test]
async fn closed_listener_leaves_no_port_file() {
    let folder = tempfile::tempdir().unwrap();
    let listener = WakeUpListener::new([folder.path()], &["heavy", "light"]).unwrap();
    let count = names(folder.path()).len();

    drop(listener);

    assert_eq!((count, names(folder.path()).len()), (2, 0));
}

#[tokio::test]
async fn port_file_of_a_dead_worker_is_deleted() {
    let folder = tempfile::tempdir().unwrap();
    let mut dead = Command::new("true").spawn().unwrap();
    dead.wait().unwrap();
    std::fs::write(folder.path().join(format!("heavy-{}.port", dead.id())), "1").unwrap();

    let _listener = WakeUpListener::new([folder.path()], &["light"]).unwrap();

    let own = format!("light-{}.port", std::process::id());
    assert_eq!(names(folder.path()), [own]);
}
