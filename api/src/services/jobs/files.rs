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

//! The files of the jobs.

use std::io::{self, BufWriter, ErrorKind};
use std::path::{Path, PathBuf};

use tokio::fs::{self, DirBuilder, File};
use tokio::io::AsyncWriteExt;

use crate::libs::crypto::{JobKey, JobPart, SealedReader};
use crate::services::jobs::error::JobError;

/// What the name of an encrypted file ends with. So none is taken for the other while a job is written anew.
const SEALED_SUFFIX: &str = "sealed";

/// A folder with two files for each job: the circuits that its program sent, and what they measured.
#[derive(Debug, Clone)]
pub struct JobFiles {
    circuits: PathBuf,
    data: PathBuf,
    /// The longest file of what a job measured, in bytes.
    pub max_data_bytes: usize,
}

impl JobFiles {
    /// Makes the folder ready, for files of what jobs measured that have at most `max_data_bytes`.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be made.
    pub async fn open(folder: &Path, max_data_bytes: usize) -> Result<Self, JobError> {
        let files = Self {
            circuits: folder.join("circuits"),
            data: folder.join("data"),
            max_data_bytes,
        };
        let mut folders = DirBuilder::new();
        // What people measure is theirs.
        folders.recursive(true).mode(0o700);
        folders.create(&files.circuits).await?;
        folders.create(&files.data).await?;
        Ok(files)
    }

    /// The file of a job's circuits, which is JSON unless the job is encrypted.
    #[must_use]
    pub fn circuits_of(&self, job_id: &str, is_encrypted: bool) -> PathBuf {
        name_form(self.circuits.join(format!("{job_id}.json")), is_encrypted)
    }

    /// The file of what a job measured, which numpy opens unless the job is encrypted.
    #[must_use]
    pub fn data_of(&self, job_id: &str, is_encrypted: bool) -> PathBuf {
        name_form(self.data.join(format!("{job_id}.npz")), is_encrypted)
    }

    /// Keeps the circuits of a job.
    ///
    /// # Errors
    ///
    /// Fails if they cannot be written.
    pub async fn write_circuits(
        &self,
        job_id: &str,
        content: &[u8],
        is_encrypted: bool,
    ) -> Result<(), JobError> {
        let path = self.circuits_of(job_id, is_encrypted);
        let part = path.with_extension("part");
        let mut file = File::create(&part).await?;
        file.write_all(content).await?;
        // The name says that it is whole, so that it has to be on the disk before.
        file.sync_all().await?;
        fs::rename(part, path).await?;
        Ok(())
    }

    /// Begins the file of what a job measured, which has no name of its own before it is whole.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be made.
    pub async fn create_data(&self, job_id: &str, is_encrypted: bool) -> Result<File, JobError> {
        let part = self.data_of(job_id, is_encrypted).with_extension("part");
        let mut options = File::options();
        // It is read while it is written.
        options.read(true).write(true).create(true).truncate(true);
        Ok(options.open(part).await?)
    }

    /// Keeps the file of what a job measured, now that it is whole.
    ///
    /// # Errors
    ///
    /// Fails if it is not there.
    pub async fn keep_data(&self, job_id: &str, is_encrypted: bool) -> Result<(), JobError> {
        let path = self.data_of(job_id, is_encrypted);
        fs::rename(path.with_extension("part"), path).await?;
        Ok(())
    }

    /// Removes what there is of the file of what a job measured.
    ///
    /// # Errors
    ///
    /// Fails if it is there and cannot be removed.
    pub async fn remove_data(&self, job_id: &str) -> Result<(), JobError> {
        for is_encrypted in [false, true] {
            remove_with_part(self.data_of(job_id, is_encrypted)).await?;
        }
        Ok(())
    }

    /// Removes the files of a job, as far as it has any.
    ///
    /// # Errors
    ///
    /// Fails if one is there and cannot be removed.
    pub async fn remove(&self, job_id: &str) -> Result<(), JobError> {
        for is_encrypted in [false, true] {
            self.remove_form(job_id, is_encrypted).await?;
        }
        Ok(())
    }

    /// Removes the encrypted files of a job, or those in the clear, as far as it has any.
    pub(super) async fn remove_form(
        &self,
        job_id: &str,
        is_encrypted: bool,
    ) -> Result<(), JobError> {
        remove_with_part(self.circuits_of(job_id, is_encrypted)).await?;
        remove_with_part(self.data_of(job_id, is_encrypted)).await
    }

    /// Writes the files that a job has in the clear encrypted beside these, and gives how many bytes they have then.
    pub(super) async fn encrypt(&self, job_id: &str, key: &JobKey) -> Result<u64, JobError> {
        self.convert(job_id, key, true).await
    }

    /// Writes the encrypted files of a job in the clear beside these, and gives how many bytes they have then.
    pub(super) async fn decrypt(&self, job_id: &str, key: &JobKey) -> Result<u64, JobError> {
        self.convert(job_id, key, false).await
    }

    async fn convert(
        &self,
        job_id: &str,
        key: &JobKey,
        is_encrypted: bool,
    ) -> Result<u64, JobError> {
        let circuits = |is_encrypted| self.circuits_of(job_id, is_encrypted);
        let data = |is_encrypted| self.data_of(job_id, is_encrypted);
        let files = [
            (
                JobPart::Circuits,
                circuits(!is_encrypted),
                circuits(is_encrypted),
            ),
            (
                JobPart::Measurements,
                data(!is_encrypted),
                data(is_encrypted),
            ),
        ];
        let key = key.clone();
        let converting = tokio::task::spawn_blocking(move || {
            let mut bytes = 0;
            for (part, from, to) in files {
                bytes += convert_file(&key, part, &from, &to, is_encrypted)?;
            }
            Ok(bytes)
        });
        converting.await.map_err(io::Error::from)?
    }
}

/// The name of a file as it is encrypted, or not.
fn name_form(path: PathBuf, is_encrypted: bool) -> PathBuf {
    if is_encrypted {
        path.with_added_extension(SEALED_SUFFIX)
    } else {
        path
    }
}

/// Writes a file encrypted or in the clear under another name, if there is one, and gives its length.
fn convert_file(
    key: &JobKey,
    part: JobPart,
    from: &Path,
    to: &Path,
    is_encrypted: bool,
) -> Result<u64, JobError> {
    let source = match std::fs::File::open(from) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(0),
        source => source?,
    };
    let unfinished = to.with_extension("part");
    let mut target = BufWriter::new(std::fs::File::create(&unfinished)?);
    if is_encrypted {
        key.seal_stream(part, source, &mut target)?;
    } else {
        let sealed = key
            .open_file(part, source.metadata()?.len())
            .map_err(|_| JobError::Broken(format!("the file {}", from.display())))?;
        io::copy(&mut SealedReader::new(source, sealed), &mut target)?;
    }
    let target = target.into_inner().map_err(io::Error::from)?;
    // The name says that it is whole, so that it has to be on the disk before.
    target.sync_all()?;
    std::fs::rename(unfinished, to)?;
    Ok(target.metadata()?.len())
}

/// Removes a file, and what broke off while it was written, as far as they are there.
async fn remove_with_part(path: PathBuf) -> Result<(), JobError> {
    for path in [path.with_extension("part"), path] {
        match fs::remove_file(path).await {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}
