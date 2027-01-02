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

//! The jobs of a cloud.
//!
//! A program asks for a [`Job`], and then uploads the file with its circuits. A [`Courier`] takes the file to the device
//! over its link, and fetches the file of what was measured. In between, the device tells how the job goes, in a
//! [`JobUpdate`].

mod check;
mod conversion;
mod courier;
mod download;
mod error;
mod files;
mod job;
mod measurements;
mod seal;
mod statistics;
mod store;

pub use check::find_faults;
pub use courier::{Courier, MAX_UPDATE};
pub use download::Download;
pub use error::JobError;
pub use files::JobFiles;
pub use job::{
    Data, Delivery, Job, JobResult, JobShape, JobSource, JobStatus, JobUpdate, Reason,
    ResultCircuit, Stage, Timestamps,
};
pub use measurements::{Measurement, Signal, list_measurements, read_measurement};
pub use seal::JobSeal;
pub use statistics::JobStatistics;
pub use store::{JobFilter, JobNews, Jobs, NewJob};
