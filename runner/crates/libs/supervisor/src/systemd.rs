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

//! Telling systemd that the process is alive, for a unit with WatchdogSec, which restarts it
//! when told nothing for that long; a datagram on NOTIFY_SOCKET, as sd_notify sends it

use std::os::unix::net::UnixDatagram;
use std::time::Duration;
use std::{env, thread};

/// Sends systemd the message, e.g. WATCHDOG=1, if it runs this process; else nothing. A
/// message systemd has no room for, as it has not read those before, is dropped.
pub fn notify(message: &str) {
    if let Some(address) = env::var_os("NOTIFY_SOCKET").filter(|address| !address.is_empty()) {
        notify_socket(&address.to_string_lossy(), message);
    }
}

/// Sends the message to the socket of the address, which starts with @ for one of the
/// abstract namespace
pub fn notify_socket(address: &str, message: &str) {
    let Ok(sender) = UnixDatagram::unbound() else {
        return;
    };
    // Linux queues 10 unread datagrams and blocks the next sender, which would stall qrace-backend
    // start's watch of its children; the next notification follows anyway
    if sender.set_nonblocking(true).is_err() {
        return;
    }
    if let Err(error) = send_datagram(&sender, address, message.as_bytes())
        && !is_no_room(&error)
    {
        tracing::warn!("cannot notify systemd: {error}");
    }
}

/// The WatchdogSec systemd set for this process, or none if it set none for it
pub fn watchdog_seconds() -> Option<f64> {
    watchdog_of(
        env::var("WATCHDOG_USEC").ok().as_deref(),
        env::var("WATCHDOG_PID").ok().as_deref(),
        std::process::id(),
    )
}

/// The watchdog's seconds of the values of WATCHDOG_USEC and WATCHDOG_PID in the process
pub fn watchdog_of(microseconds: Option<&str>, pid: Option<&str>, own: u32) -> Option<f64> {
    if let Some(pid) = pid.filter(|pid| !pid.is_empty())
        && pid.trim().parse() != Ok(own)
    {
        return None;
    }
    let microseconds: u64 = microseconds?.trim().parse().ok()?;
    Some(microseconds as f64 / 1e6)
}

/// Tells systemd the process is alive every interval for as long as it is on time, which a
/// thread does beside the work, so that systemd restarts a process that falls behind
// the two functions are arguments so that tests can give their own
pub fn keep_watchdog_fed_while_on_time(
    is_on_time: impl Fn() -> bool,
    interval: Duration,
    tell: impl Fn(&str),
) {
    while is_on_time() {
        tell("WATCHDOG=1");
        thread::sleep(interval);
    }
}

/// Sends the datagram to the socket of the address
fn send_datagram(sender: &UnixDatagram, address: &str, message: &[u8]) -> std::io::Result<usize> {
    #[cfg(target_os = "linux")]
    if let Some(name) = address.strip_prefix('@') {
        use std::os::linux::net::SocketAddrExt;
        let address = std::os::unix::net::SocketAddr::from_abstract_name(name)?;
        return sender.send_to_addr(message, &address);
    }
    sender.send_to(message, address)
}

/// Whether the datagram was refused only because the socket has no room for it
fn is_no_room(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{OutOfMemory, WouldBlock};
    // macOS refuses a datagram it has no room for with ENOBUFS
    matches!(error.kind(), WouldBlock | OutOfMemory)
        || error.raw_os_error() == Some(rustix::io::Errno::NOBUFS.raw_os_error())
}
