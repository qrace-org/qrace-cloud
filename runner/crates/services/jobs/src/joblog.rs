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

//! A device's job supervisor log, which the API's and the workers' processes may write at
//! once: each line stamped in UTC, rotated into numbered backups as it grows

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::Utc;
use qrace_backend_db::FileLock;

/// A job supervisor log
#[derive(Debug, Clone)]
pub struct JobLog {
    file: PathBuf,
    max_bytes: u64,
    backup_count: u32,
}

impl JobLog {
    /// The log of the file, rotated once it would grow past `max_bytes`, 0 for never,
    /// keeping `backup_count` backups
    pub fn new(file: impl Into<PathBuf>, max_bytes: i64, backup_count: i64) -> Self {
        Self {
            file: file.into(),
            max_bytes: u64::try_from(max_bytes).unwrap_or(0),
            backup_count: u32::try_from(backup_count).unwrap_or(0),
        }
    }

    /// Writes the error, as `[2026-01-01T00:00:00.000Z] ERROR: message`
    pub fn error(&self, message: &str) -> io::Result<()> {
        let time = Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ");
        let line = format!("[{time}] ERROR: {message}\n");
        let _lock = FileLock::acquire(&self.file.with_extension("lock"))?;
        let mut file = self.open_log()?;
        let size = file.metadata()?.len();
        let is_full =
            self.max_bytes > 0 && size > 0 && size + line.chars().count() as u64 >= self.max_bytes;
        if is_full && self.backup_count > 0 {
            drop(file);
            self.rotate()?;
            file = self.open_log()?;
        }
        file.write_all(line.as_bytes())
    }

    /// The log file, open to be added to
    fn open_log(&self) -> io::Result<File> {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file)
    }

    /// Moves the log to its first backup, and each backup to the next
    fn rotate(&self) -> io::Result<()> {
        let backup = |number: u32| {
            let mut name = self.file.clone().into_os_string();
            name.push(format!(".{number}"));
            PathBuf::from(name)
        };
        for number in (1..self.backup_count).rev() {
            rename_if_there(&backup(number), &backup(number + 1))?;
        }
        rename_if_there(&self.file, &backup(1))
    }
}

/// Renames the file, if there is one
fn rename_if_there(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
