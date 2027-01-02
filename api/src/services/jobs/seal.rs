// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! What is encrypted of the jobs of encrypted projects, and who opens it.

use crate::libs::crypto::{JobKey, JobPart};
use crate::services::accounts::OpenProject;
use crate::services::jobs::error::JobError;
use crate::services::jobs::job::Job;

/// The answer to the token of a job that ended before its project was encrypted.
const NOT_BY_TOKEN: &str = "the project was encrypted after the job had ended, and the job's own token does not open it: use one of the project";

/// What of a job of an encrypted project is only for those who can open that, as the database has it.
#[derive(Debug, Clone, Default)]
pub struct JobSeal {
    /// The key of the job, encrypted with that of its project. Empty once the project is deleted.
    pub(super) by_project: String,
    /// The same, encrypted with what the token of the job gives. Empty too if the job ended before its project was encrypted.
    pub(super) by_token: String,
    /// The fingerprint of the runner that may have the key.
    pub(super) runner: String,
    /// The public key that the runner was last given it for.
    pub(super) given_to: Option<String>,
    pub(super) circuit_name: Option<String>,
    pub(super) reason: Option<String>,
    /// Lists leave it out.
    pub(super) result: Option<String>,
}

impl Job {
    /// Whether it is of an encrypted project, so that [`Job::open`] takes its key.
    #[must_use]
    pub fn is_encrypted(&self) -> bool {
        self.seal.is_some()
    }

    /// Whether its runner was given its key for a public key, or has not been given any.
    #[must_use]
    pub fn is_given_to(&self, public_key: &str) -> bool {
        let given_to = self.seal.as_ref().and_then(|seal| seal.given_to.as_deref());
        given_to.is_none_or(|given| given == public_key)
    }

    /// Opens the key of the job with its project. None if it is not encrypted.
    ///
    /// # Errors
    ///
    /// Fails if the project was deleted, or if somebody has changed the database.
    pub fn open_key(&self, project: &OpenProject) -> Result<Option<JobKey>, JobError> {
        let Some(seal) = self.find_seal()? else {
            return Ok(None);
        };
        Ok(Some(project.open_job_key(&self.id, &seal.by_project)?))
    }

    /// Opens the key of the job with its own token. None if it is not encrypted.
    ///
    /// # Errors
    ///
    /// Fails as [`Job::open_key`] does, or if the job was encrypted only after it had its token.
    pub fn open_key_with_token(&self, token: &str) -> Result<Option<JobKey>, JobError> {
        let Some(seal) = self.find_seal()? else {
            return Ok(None);
        };
        if seal.by_token.is_empty() {
            return Err(JobError::Locked(NOT_BY_TOKEN));
        }
        let key = JobKey::open_with_token(token, &self.id, &seal.by_token);
        Ok(Some(key.map_err(|_| self.report_broken("key"))?))
    }

    /// Opens what is encrypted of the job, but for its files.
    ///
    /// # Errors
    ///
    /// Fails if it was not encrypted with the key.
    pub fn open(&mut self, key: &JobKey) -> Result<(), JobError> {
        let Some(seal) = &self.seal else {
            return Ok(());
        };
        let open = |part, sealed: &Option<String>, name| {
            let opened = sealed.as_ref().map(|sealed| key.open_text(part, sealed));
            opened.transpose().map_err(|_| self.report_broken(name))
        };
        let circuit_name = open(JobPart::CircuitName, &seal.circuit_name, "circuit name")?;
        let reason = open(JobPart::Reason, &seal.reason, "reason")?;
        let result = open(JobPart::Result, &seal.result, "result")?
            .map(serde_json::value::RawValue::from_string)
            .transpose()
            .map_err(|_| self.report_broken("result"))?;
        self.shape.circuit_name = circuit_name;
        self.reason = reason.or(self.reason.take());
        self.result = result;
        Ok(())
    }

    /// The fingerprint of the runner that may have the key.
    pub(super) fn open_runner(&self, key: &JobKey) -> Result<String, JobError> {
        let sealed = self.seal.as_ref().map_or("", |seal| &seal.runner);
        let runner = key.open_text(JobPart::Runner, sealed);
        runner.map_err(|_| self.report_broken("runner"))
    }

    fn find_seal(&self) -> Result<Option<&JobSeal>, JobError> {
        match &self.seal {
            Some(seal) if seal.by_project.is_empty() => Err(JobError::Gone),
            seal => Ok(seal.as_ref()),
        }
    }

    /// The error of something that no key opens which should.
    fn report_broken(&self, what: &str) -> JobError {
        JobError::Broken(format!("the {what} of job {}", self.id))
    }
}
