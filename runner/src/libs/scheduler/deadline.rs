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

//! The deadline a worker sets itself, which the process that started it checks from outside
//!
//! A worker stuck in a call that never returns cannot notice it, but the process that started
//! it can. A supervised worker reports each deadline it sets, as seconds from then, to the
//! supervisor over its standard input, a socket.

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The time by which a worker is to set its deadline again
#[derive(Debug, Clone, Default)]
pub struct WorkerDeadline {
    // shared (`Arc`) by the clones: the worker's loop sets it while another thread, a watchdog
    // or a socket's reader, reads or sets it, one at a time (`Mutex`)
    at: Arc<Mutex<Option<Instant>>>,
    report: Option<Arc<Mutex<UnixStream>>>,
}

impl WorkerDeadline {
    /// None, until one is set
    pub fn new() -> Self {
        Self::default()
    }

    /// A deadline that also reports each setting over the socket
    pub fn reporting(socket: UnixStream) -> Self {
        Self {
            at: Arc::default(),
            report: Some(Arc::new(Mutex::new(socket))),
        }
    }

    /// Sets the deadline the seconds from now; infinity for none
    pub fn set_in(&self, seconds: f64) {
        let at = find_instant_in(seconds);
        *lock_even_if_poisoned(&self.at) = at;
        self.report_setting(seconds);
    }

    /// The seconds to the deadline, negative once it has passed, infinity while there is none
    pub fn seconds_left(&self) -> f64 {
        match *lock_even_if_poisoned(&self.at) {
            None => f64::INFINITY,
            Some(at) => {
                let now = Instant::now();
                match at.checked_duration_since(now) {
                    Some(left) => left.as_secs_f64(),
                    None => -now.duration_since(at).as_secs_f64(),
                }
            }
        }
    }

    /// Tells the supervisor, if there is one, of the deadline set
    fn report_setting(&self, seconds: f64) {
        if let Some(report) = &self.report {
            let mut socket = lock_even_if_poisoned(report);
            // the supervisor may be gone, which leaves nothing to keep the deadline for
            let _ = socket.write_all(format!("{seconds}\n").as_bytes());
        }
    }
}

/// The moment the seconds from now; none where they reach no moment, as infinity does
fn find_instant_in(seconds: f64) -> Option<Instant> {
    let duration = Duration::try_from_secs_f64(seconds.max(0.0)).ok()?;
    Instant::now().checked_add(duration)
}

/// Locks a mutex, even one that a panicking thread held
// the returned guard unlocks the mutex when it is dropped
fn lock_even_if_poisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
