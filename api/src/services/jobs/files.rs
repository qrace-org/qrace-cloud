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

use crate::services::devices::Answer;
use crate::services::jobs::error::JobError;

/// A folder with two files for each job: the circuits that its program sent, and what they measured.
#[derive(Debug, Clone)]
pub struct JobFiles {
    circuits: PathBuf,
    data: PathBuf,
    /// The longest file of what a job measured, in bytes.
    max_data_bytes: usize,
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
        finish(file, &part, &path).await
    }

    /// Keeps what a job measured, piece by piece as its device sends it, and gives its length. It gives none, and keeps no
    /// file, if it is too long.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be written, or if the answer breaks off, which leaves no file.
    pub async fn write_data(
        &self,
        job_id: &str,
        answer: Answer,
    ) -> Result<Option<usize>, JobError> {
        let path = self.data_of(job_id);
        let part = path.with_extension("part");
        let mut file = File::create(&part).await?;
        let written = write_pieces(&mut file, answer, self.max_data_bytes).await;
        if !matches!(written, Ok(Some(_))) {
            fs::remove_file(&part).await?;
            return written;
        }
        finish(file, &part, &path).await?;
        written
    }

    /// Removes the files of a job, as far as it has any.
    ///
    /// # Errors
    ///
    /// Fails if one is there and cannot be removed.
    pub async fn remove(&self, job_id: &str) -> Result<(), JobError> {
        let whole = [self.circuits_of(job_id), self.data_of(job_id)];
        // What broke off while it was written.
        let parts = whole.each_ref().map(|path| path.with_extension("part"));
        for path in whole.into_iter().chain(parts) {
            match fs::remove_file(path).await {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
                _ => {}
            }
        }
        Ok(())
    }
}

/// Writes the body of an answer as it comes, and gives its length, or none if it has more than `max_bytes`.
async fn write_pieces(
    file: &mut File,
    mut answer: Answer,
    max_bytes: usize,
) -> Result<Option<usize>, JobError> {
    let mut length = 0;
    while let Some(piece) = answer.read_piece().await? {
        length += piece.len();
        if length > max_bytes {
            return Ok(None);
        }
        file.write_all(&piece).await?;
    }
    Ok(Some(length))
}

/// Gives a file its name once it is whole and on the disk.
async fn finish(file: File, part: &Path, path: &Path) -> Result<(), JobError> {
    file.sync_all().await?;
    fs::rename(part, path).await?;
    Ok(())
}
