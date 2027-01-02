// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The key of one job

use zeroize::Zeroizing;

use crate::libs::crypto::key::{Key, NotOpened};
use crate::libs::crypto::key_pair::KeyPair;
use crate::libs::crypto::sealed_file;

/// The key of a job of an encrypted project, which all that the runner keeps of its contents is
/// encrypted with
#[derive(Debug, Clone)]
pub struct JobKey {
    job_id: String,
    key: Key,
}

/// What of a job is encrypted. Each has a label of its own, so that none can be put in place of
/// another
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobPart {
    /// the file that it is uploaded as
    Circuits,
    /// what its run needs of its preprocessing, which the cloud never gets
    Preprocessed,
    /// a line of its experiments' log, which the cloud never gets
    Log,
    /// its results file
    Measurements,
    Result,
    /// why it failed or was cancelled
    Reason,
}

impl JobKey {
    /// The key of the job
    pub fn new(job_id: impl Into<String>, key: Key) -> Self {
        Self {
            job_id: job_id.into(),
            key,
        }
    }

    /// Opens the key of the job that the cloud encrypted for this runner
    pub fn open(pair: &KeyPair, job_id: &str, sealed: &str) -> Result<Self, NotOpened> {
        let key = pair.open_key(sealed, &label_key(job_id))?;
        Ok(Self::new(job_id, key))
    }

    /// Encrypts the key for a runner, as the cloud does
    pub fn seal_for(&self, pair: &KeyPair) -> Result<String, NotOpened> {
        pair.seal_key(&self.key, &label_key(&self.job_id))
    }

    /// Encrypts a text of the job, as text
    pub fn seal_text(&self, part: JobPart, text: &str) -> String {
        self.key.seal(text.as_bytes(), &self.label(part))
    }

    /// Opens a text of the job
    pub fn open_text(&self, part: JobPart, sealed: &str) -> Result<Zeroizing<String>, NotOpened> {
        let content = self.key.open(sealed, &self.label(part))?;
        let text = std::str::from_utf8(&content).map_err(|_| NotOpened)?;
        Ok(Zeroizing::new(text.to_owned()))
    }

    /// Encrypts a whole file of the job, in pieces
    pub fn seal_file(&self, part: JobPart, content: &[u8]) -> Vec<u8> {
        sealed_file::seal_file(&self.key, content, &self.label(part))
    }

    /// Opens a whole file of the job
    pub fn open_file(&self, part: JobPart, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, NotOpened> {
        sealed_file::open_file(&self.key, sealed, &self.label(part))
    }

    /// What the part is encrypted with the name of
    fn label(&self, part: JobPart) -> String {
        let name = match part {
            JobPart::Circuits => "circuits",
            JobPart::Preprocessed => "preprocessed circuits",
            JobPart::Log => "log",
            JobPart::Measurements => "measurements",
            JobPart::Result => "result",
            JobPart::Reason => "reason",
        };
        format!("the {name} of job {}", self.job_id)
    }
}

/// What the key of a job is encrypted for its runner with the name of
fn label_key(job_id: &str) -> String {
    format!("the key of job {job_id} for its runner")
}
