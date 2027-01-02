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

//! The jobs: the files they are uploaded as, how they are kept and queued, and the steps a
//! worker takes them through, its tasks, to their results

pub mod actions;
pub mod agenda;
pub mod file;
mod job;
mod joblog;
pub mod queue;
pub mod stages;
pub mod steps;
mod store;
pub mod tasks;
pub mod updates;
pub mod upkeep;

use crate::services::devices::DeviceResources;
pub use agenda::{Agenda, WaitingJob};
pub use file::{CheckFile, JobFile, SealedJobFile};
pub use job::{
    Job, JobResult, JobResultCircuit, JobStatus, Memory, Reason, Stage, TimestampPair, Timestamps,
};
pub use joblog::JobLog;
pub use queue::{ClaimedJob, ExecutionClaim};
pub use store::{JobError, JobsStore, Queuing, SealedKey};

/// The device's jobs, as its worker keeps them
pub fn store_of(device: &DeviceResources) -> JobsStore {
    JobsStore::new(device.db.clone(), device.name())
}
