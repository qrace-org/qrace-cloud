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

//! The keys of the jobs of encrypted projects. A runner encrypts and opens the same.

use std::io::{self, Read, Write};

use zeroize::Zeroizing;

use super::key::{Key, NotOpened};
use super::key_pair::PublicKey;
use super::key_ring::KeyRing;
use super::sealed_file::{SealedFile, seal_file, seal_stream};

/// What the token of a job gives a key for.
const TOKEN_PURPOSE: &str = "the key of the job of a token";

/// What encrypts a job: what is sent of it to its device, what comes back, and what is kept.
#[derive(Debug, Clone)]
pub struct JobKey {
    job_id: String,
    key: Key,
}

/// What of a job is encrypted, so that nothing can be put in place of something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobPart {
    /// The file that its program sends.
    Circuits,
    /// The name of its first circuit, which no runner gets.
    CircuitName,
    /// The key of the runner that may have it, which no runner gets.
    Runner,
    /// The file of what it measured.
    Measurements,
    Result,
    /// Why it failed or was cancelled.
    Reason,
}

impl JobKey {
    /// The key of a job, as its runner has it once it has opened what the cloud gave it.
    #[must_use]
    pub fn new(job_id: &str, key: Key) -> Self {
        Self {
            job_id: job_id.to_owned(),
            key,
        }
    }

    /// Makes the key of a new job.
    #[must_use]
    pub fn generate(job_id: &str) -> Self {
        Self::new(job_id, Key::generate())
    }

    /// Encrypts the key with that of the job's project.
    #[must_use]
    pub fn seal_with(&self, project: &KeyRing) -> String {
        project.seal_key(&self.key, &label_key(&self.job_id))
    }

    /// Opens a key that was encrypted with [`JobKey::seal_with`].
    ///
    /// # Errors
    ///
    /// Fails if it is of another project or job.
    pub fn open_with(project: &KeyRing, job_id: &str, sealed: &str) -> Result<Self, NotOpened> {
        let key = project.open_key(sealed, &label_key(job_id))?;
        Ok(Self::new(job_id, key))
    }

    /// Encrypts the key with what the job's own token gives.
    #[must_use]
    pub fn seal_with_token(&self, token: &str) -> String {
        Key::derive(token.as_bytes(), TOKEN_PURPOSE).seal_key(&self.key, &label_key(&self.job_id))
    }

    /// Opens a key that was encrypted with [`JobKey::seal_with_token`].
    ///
    /// # Errors
    ///
    /// Fails if the token is that of another job.
    pub fn open_with_token(token: &str, job_id: &str, sealed: &str) -> Result<Self, NotOpened> {
        let key = Key::derive(token.as_bytes(), TOKEN_PURPOSE);
        let key = key.open_key(sealed, &label_key(job_id))?;
        Ok(Self::new(job_id, key))
    }

    /// Encrypts the key for the public key of a runner.
    ///
    /// # Errors
    ///
    /// Fails if that is no key.
    pub fn seal_for(&self, runner: &PublicKey) -> Result<String, NotOpened> {
        let label = format!("{} for its runner", label_key(&self.job_id));
        runner.seal_key(&self.key, &label)
    }

    /// Encrypts a text of the job.
    #[must_use]
    pub fn seal_text(&self, part: JobPart, text: &str) -> String {
        self.key.seal(text.as_bytes(), &self.label(part))
    }

    /// Opens a text of the job.
    ///
    /// # Errors
    ///
    /// Fails if it is of another job or part, or if it has changed.
    pub fn open_text(&self, part: JobPart, sealed: &str) -> Result<String, NotOpened> {
        let content: Zeroizing<Vec<u8>> = self.key.open(sealed, &self.label(part))?;
        String::from_utf8(content.to_vec()).map_err(|_| NotOpened)
    }

    /// Encrypts a whole file of the job, piece by piece.
    #[must_use]
    pub fn seal_file(&self, part: JobPart, content: &[u8]) -> Vec<u8> {
        seal_file(&self.key, content, &self.label(part))
    }

    /// Encrypts a whole file of the job as [`JobKey::seal_file`] does, without having all of it in memory.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be read or written.
    pub fn seal_stream(
        &self,
        part: JobPart,
        content: impl Read,
        sealed: impl Write,
    ) -> io::Result<()> {
        seal_stream(&self.key, content, sealed, &self.label(part))
    }

    /// Opens the pieces of an encrypted file of the job, which has so many bytes.
    ///
    /// # Errors
    ///
    /// Fails if no encrypted file is as long.
    pub fn open_file(&self, part: JobPart, sealed_length: u64) -> Result<SealedFile, NotOpened> {
        SealedFile::new(self.key.clone(), self.label(part), sealed_length)
    }

    fn label(&self, part: JobPart) -> String {
        let name = match part {
            JobPart::Circuits => "circuits",
            JobPart::CircuitName => "circuit name",
            JobPart::Runner => "runner",
            JobPart::Measurements => "measurements",
            JobPart::Result => "result",
            JobPart::Reason => "reason",
        };
        format!("the {name} of job {}", self.job_id)
    }
}

fn label_key(job_id: &str) -> String {
    format!("the key of job {job_id}")
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    use super::super::sealed_file::SealedReader;
    use super::*;
    use crate::libs::crypto::KeyPair;

    const JOB_ID: &str = "1a2b";
    /// What the key of 32 sevens encrypts for a pair, which the tests of the runner have too.
    const PRIVATE: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
    const PUBLIC: &str = "j0DFrbaPJWJK5bIU6nZ6bslNgp09e14a0bpvPiE4KF8";
    const SEALED_KEY: &str = "A8dQhQJruhPMbiW1OmhSFnNEizW-TPZWFxVbfTMdzTfTJGxKjoX7W3pt5q0TF6L0N-IkKAr9ymuDWqdbVD7foFVybrgAuRu3reBSgkeD19g";
    const SEALED_RESULT: &str = "ll1-GcpnR7tS-lj329z6n2H931DFic0nbW2RvOrYsiCoDmerCRj7sPtaO6Q";
    const SEALED_CIRCUITS: [u8; 44] = [
        152, 248, 108, 203, 48, 97, 113, 118, 137, 4, 135, 109, 10, 175, 77, 221, 132, 164, 15,
        197, 5, 177, 162, 124, 171, 196, 119, 18, 255, 183, 242, 219, 181, 126, 170, 42, 207, 172,
        177, 156, 232, 79, 118, 35,
    ];

    fn get_key() -> JobKey {
        JobKey::new(JOB_ID, Key::read(&[7; 32]).unwrap())
    }

    #[test]
    fn what_a_runner_encrypted_opens_and_it_opens_what_is_encrypted_here() {
        let key = get_key();
        let private = Key::read(&URL_SAFE_NO_PAD.decode(PRIVATE).unwrap()).unwrap();
        let outer = Key::generate();
        let sealed = outer.seal_key(&private, "a pair");
        let runner = KeyPair::open_with(&outer, &sealed, "a pair").unwrap();
        assert_eq!(runner.public().as_str(), PUBLIC);

        let mut circuits = String::new();
        let file = key.open_file(JobPart::Circuits, 44).unwrap();
        let mut reader = SealedReader::new(Cursor::new(SEALED_CIRCUITS), file);
        reader.read_to_string(&mut circuits).unwrap();
        let for_runner = key.seal_for(runner.public()).unwrap();

        assert_eq!(circuits, "bell");
        assert_eq!(
            key.open_text(JobPart::Result, SEALED_RESULT).unwrap(),
            "bell"
        );
        for sealed in [SEALED_KEY, &for_runner] {
            let label = "the key of job 1a2b for its runner";
            assert!(runner.open_key(sealed, label).unwrap() == key.key);
        }
    }

    #[test]
    fn a_key_opens_with_its_project_and_its_token_for_its_job_alone() {
        let (key, project) = (get_key(), KeyRing::new(Key::generate()));
        let (by_project, by_token) = (key.seal_with(&project), key.seal_with_token("a"));

        let other = KeyRing::new(Key::generate());
        for (opened, is_expected) in [
            (JobKey::open_with(&project, JOB_ID, &by_project), true),
            (JobKey::open_with(&project, "3c4d", &by_project), false),
            (JobKey::open_with(&other, JOB_ID, &by_project), false),
            (JobKey::open_with_token("a", JOB_ID, &by_token), true),
            (JobKey::open_with_token("a", "3c4d", &by_token), false),
            (JobKey::open_with_token("b", JOB_ID, &by_token), false),
        ] {
            assert_eq!(
                opened.is_ok_and(|opened| opened.key == key.key),
                is_expected
            );
        }
    }

    #[test]
    fn a_text_of_a_job_is_not_taken_for_another() {
        let key = get_key();
        let sealed = key.seal_text(JobPart::Reason, "bell");

        assert_eq!(key.open_text(JobPart::Reason, &sealed).unwrap(), "bell");
        assert!(key.open_text(JobPart::Result, &sealed).is_err());
        let other = JobKey::new("3c4d", key.key.clone());
        assert!(other.open_text(JobPart::Reason, &sealed).is_err());
    }
}
