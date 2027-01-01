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

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use tokio::fs::{self, DirBuilder, File};
use tokio::io::AsyncWriteExt;

use crate::services::jobs::error::JobError;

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

    /// The file of a job's circuits, which is JSON.
    #[must_use]
    pub fn circuits_of(&self, job_id: &str) -> PathBuf {
        self.circuits.join(format!("{job_id}.json"))
    }

    /// The file of what a job measured, which numpy opens.
    #[must_use]
    pub fn data_of(&self, job_id: &str) -> PathBuf {
        self.data.join(format!("{job_id}.npz"))
    }

    /// Keeps the circuits of a job.
    ///
    /// # Errors
    ///
    /// Fails if they cannot be written.
    pub async fn write_circuits(&self, job_id: &str, content: &[u8]) -> Result<(), JobError> {
        let path = self.circuits_of(job_id);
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
    pub async fn create_data(&self, job_id: &str) -> Result<File, JobError> {
        let part = self.data_of(job_id).with_extension("part");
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
    pub async fn keep_data(&self, job_id: &str) -> Result<(), JobError> {
        let path = self.data_of(job_id);
        fs::rename(path.with_extension("part"), path).await?;
        Ok(())
    }

    /// Removes what there is of the file of what a job measured.
    ///
    /// # Errors
    ///
    /// Fails if it is there and cannot be removed.
    pub async fn remove_data(&self, job_id: &str) -> Result<(), JobError> {
        remove_with_part(self.data_of(job_id)).await
    }

    /// Removes the files of a job, as far as it has any.
    ///
    /// # Errors
    ///
    /// Fails if one is there and cannot be removed.
    pub async fn remove(&self, job_id: &str) -> Result<(), JobError> {
        remove_with_part(self.circuits_of(job_id)).await?;
        self.remove_data(job_id).await
    }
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
