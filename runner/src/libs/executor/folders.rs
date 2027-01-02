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

//! The folders of experiments in a data directory, laid out as quantify-core laid them
//! out, {datadir}/{YYYYmmDD}/{tuid}-{name}, and each experiment's log

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Local;

use crate::libs::crypto::{JobKey, JobPart};
use crate::libs::executor::ExecutorError;

/// A time-based unique identifier, a TUID: YYYYmmDD-HHMMSS-sss-{six hexadecimal digits}
pub fn generate_tuid() -> String {
    let now = Local::now().format("%Y%m%d-%H%M%S-%6f").to_string();
    let random = uuid::Uuid::new_v4().simple().to_string();
    format!("{}-{}", &now[..19], &random[..6])
}

/// Creates the folder of the experiment, if it does not exist yet
pub fn create_exp_folder(data_dir: &Path, tuid: &str) -> Result<PathBuf, ExecutorError> {
    let folder = get_day_folder(data_dir, tuid).join(tuid);
    fs::create_dir_all(&folder).map_err(|error| ExecutorError::io(&folder, error))?;
    Ok(folder)
}

/// The folder of the experiment, whatever its name
pub fn locate_experiment_folder(data_dir: &Path, tuid: &str) -> Result<PathBuf, ExecutorError> {
    let day = get_day_folder(data_dir, tuid);
    let entries = fs::read_dir(&day).map_err(|error| ExecutorError::io(&day, error))?;
    for entry in entries {
        let entry = entry.map_err(|error| ExecutorError::io(&day, error))?;
        if entry.file_name().to_string_lossy().contains(tuid) {
            return Ok(entry.path());
        }
    }
    Err(ExecutorError::Refused(format!(
        "File with tuid: {tuid} was not found."
    )))
}

/// Logs an experiment's messages to log.txt in its folder, as the Python backend's. With a key, each
/// message is a line that is encrypted with it
#[derive(Debug, Clone)]
pub struct ExperimentLogger {
    file: PathBuf,
    key: Option<JobKey>,
}

impl ExperimentLogger {
    /// The logger of the experiment whose folder exists
    pub fn new(data_dir: &Path, tuid: &str) -> Result<Self, ExecutorError> {
        Ok(Self {
            file: locate_experiment_folder(data_dir, tuid)?.join("log.txt"),
            key: None,
        })
    }

    /// The logger, which encrypts its messages if there is a key
    pub fn with_key(self, key: Option<&JobKey>) -> Self {
        Self {
            key: key.cloned(),
            ..self
        }
    }

    /// Logs how the experiment goes
    pub fn info(&self, message: &str) {
        self.log("INFO", message);
    }

    /// Logs why the experiment failed
    pub fn error(&self, message: &str) {
        self.log("ERROR", message);
    }

    /// Appends the message; one that cannot be written is left out, and said to be
    fn log(&self, level: &str, message: &str) {
        let time = Local::now().format("%Y-%m-%d %H:%M:%S,%3f");
        let mut line = format!("{time} ▪ {level} ▪ {message}\n");
        if let Some(key) = &self.key {
            line = key.seal_text(JobPart::Log, &line) + "\n";
        }
        let written = append_text(&self.file, &line);
        if let Err(error) = written {
            tracing::warn!("{}: {error}", self.file.display());
        }
    }
}

/// The folder of the experiments of the TUID's day
fn get_day_folder(data_dir: &Path, tuid: &str) -> PathBuf {
    data_dir.join(tuid.chars().take(8).collect::<String>())
}

/// Adds the text to the end of the file, creating it if need be
fn append_text(file: &Path, text: &str) -> std::io::Result<()> {
    let mut file = OpenOptions::new().create(true).append(true).open(file)?;
    file.write_all(text.as_bytes())
}
