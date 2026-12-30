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

//! The scheduling of a worker's work: its devices taken in turn, a wait for a wake-up when
//! none has any, and the time limits of its steps, past which the worker is stuck. What the
//! work is, the worker says through [`Work`].

mod deadline;
mod limits;
mod scheduler;
pub mod wakeups;

pub use deadline::WorkerDeadline;
pub use limits::Limits;
pub use scheduler::{RunError, RunOutcome, Scheduler, StopHandle, Work};
