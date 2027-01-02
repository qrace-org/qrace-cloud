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

//! The supervisor that `qrace-runner start` runs the API and the workers under, and what tells
//! systemd that a process is alive

mod supervise;
pub mod systemd;

pub use supervise::{
    ApiHealth, ApiProcess, HEALTH_CHECK_MAX_MISSES, RestartBackOff, STUCK_EXIT_CODE, Stopped,
    SupervisedWorker, Timing, exit_code, format_line, loopback_host, read_line, start_own_watchdog,
    supervise, terminate,
};
