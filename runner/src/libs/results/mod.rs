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

//! A gate-level job's measurements: how its circuits are measured, the results file it is
//! downloaded as, its shots' memory and the linear discrimination of its IQ points.

mod file;
mod job;
mod lda;
mod meas;
mod memory;

pub use file::{read_job, read_sealed_job, save_job, save_sealed_job};
pub use job::{Acquisitions, Dataset, QuantumJob};
pub use lda::apply_linear_discriminator;
pub use meas::{MeasLevel, MeasReturn, NativeConfig};
pub use memory::{
    JobResult, JobResultCircuit, Memory, discriminate_circuit_results, get_circuit_iq_memory,
    get_job_result,
};

use qrace_control::dataset;

use crate::libs::crypto::NotOpened;

/// Why results cannot be read, written or made into memory
#[derive(Debug, thiserror::Error)]
pub enum ResultsError {
    #[error(transparent)]
    Dataset(#[from] dataset::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    NotOpened(#[from] NotOpened),
    #[error("{0}")]
    Invalid(String),
}

/// The error of results that are not what they should be, saying `message`
pub(crate) fn invalid(message: impl Into<String>) -> ResultsError {
    ResultsError::Invalid(message.into())
}
