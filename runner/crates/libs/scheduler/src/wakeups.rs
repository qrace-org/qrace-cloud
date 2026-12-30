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

//! Wakes a waiting worker when its device has work for it: an empty datagram to the loopback
//! port that the worker names in a file of the device's folder, as `<kind>-<pid>.port`
//!
//! UDP, not a Unix socket in the device's folder, whose path can pass the 104 bytes macOS
//! allows. `qrace_backend_config::folders::wake_workers` sends them.

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};

use rustix::process::{Pid, test_kill_process};
use tokio::sync::Notify;

/// The port a worker waits for wake-ups on, named in its devices' folders until dropped
#[derive(Debug)]
pub struct WakeUpListener {
    socket: tokio::net::UdpSocket,
    port_files: Vec<PathBuf>,
}

impl WakeUpListener {
    /// Listens for wake-ups of the kinds in the devices' wake-up folders
    // any collection of borrowed paths will do; `'a` is how long they are borrowed for
    pub fn new<'a>(
        folders: impl IntoIterator<Item = &'a Path>,
        kinds: &[&str],
    ) -> io::Result<Self> {
        let socket = bind_loopback()?;
        let port = socket.local_addr()?.port();
        let mut port_files = Vec::new();
        for folder in folders {
            port_files.extend(write_port_files(folder, kinds, port)?);
        }
        Ok(Self {
            socket: tokio::net::UdpSocket::from_std(socket)?,
            port_files,
        })
    }

    /// Waits for a wake-up, a notification or the timeout, taking every wake-up sent
    pub async fn wait(&self, timeout: Duration, notify: &Notify) {
        let mut byte = [0; 1];
        tokio::select! {
            _ = self.socket.recv(&mut byte) => {}
            () = notify.notified() => {}
            () = tokio::time::sleep(timeout) => {}
        }
        while self.socket.try_recv(&mut byte).is_ok() {}
    }
}

impl Drop for WakeUpListener {
    /// Deletes the port files that name this listener
    fn drop(&mut self) {
        for file in &self.port_files {
            let _ = fs::remove_file(file);
        }
    }
}

/// A socket on a free port of the loopback, which never blocks
fn bind_loopback() -> io::Result<UdpSocket> {
    let socket = UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
    socket.set_nonblocking(true)?;
    Ok(socket)
}

/// Names the port in the folder, in a file for each kind of this process
fn write_port_files(folder: &Path, kinds: &[&str], port: u16) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(folder)?;
    delete_dead_port_files(folder);
    let mut port_files = Vec::new();
    for kind in kinds {
        let file = folder.join(format!("{kind}-{}.port", std::process::id()));
        fs::write(&file, port.to_string())?;
        port_files.push(file);
    }
    Ok(port_files)
}

/// Deletes the port files that workers killed before closing their listeners left
fn delete_dead_port_files(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let pid = parse_port_file_pid(&entry.file_name().to_string_lossy());
        if let Some(pid) = pid
            && test_kill_process(pid) == Err(rustix::io::Errno::SRCH)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// The process of a `<kind>-<pid>.port` file name
fn parse_port_file_pid(name: &str) -> Option<Pid> {
    let stem = name.strip_suffix(".port")?;
    let (_, pid) = stem.rsplit_once('-')?;
    Pid::from_raw(pid.parse().ok()?)
}
