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

//! A device's job supervisor log

use std::path::{Path, PathBuf};

use qrace_runner::services::jobs::JobLog;

/// The log's files in the folder, in the order of their names
fn log_files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        // but the lock file
        .filter(|path| path.to_string_lossy().contains("job_supervisor.log"))
        .collect();
    files.sort();
    files
}

/// `[2026-01-01T00:00:00.000Z] ERROR: Job j1 failed`
fn is_stamped(line: &str, message: &str) -> bool {
    let Some((time, rest)) = line.split_once("] ERROR: ") else {
        return false;
    };
    let shape: String = time
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect();
    shape == "[0000-00-00T00:00:00.000Z" && rest == message
}

#[test]
fn job_error_is_a_plain_line_stamped_in_utc() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("job_supervisor.log");
    let log = JobLog::new(&file, 0, 0);

    log.error("Job j1 failed").unwrap();
    log.error("Job j2 failed").unwrap();

    let text = std::fs::read_to_string(file).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(is_stamped(lines[0], "Job j1 failed"), "{text}");
    assert!(is_stamped(lines[1], "Job j2 failed"), "{text}");
}

#[test]
fn job_supervisor_log_is_rotated_as_its_settings_say() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("job_supervisor.log");
    let log = JobLog::new(&file, 200, 2);

    for index in 0..20 {
        log.error(&format!("Job j{index} failed")).unwrap();
    }

    let files = log_files(folder.path());
    let names: Vec<_> = files
        .iter()
        .map(|file| file.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            "job_supervisor.log",
            "job_supervisor.log.1",
            "job_supervisor.log.2"
        ]
    );
    assert!(
        files
            .iter()
            .all(|file| file.metadata().unwrap().len() <= 200)
    );
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.lines().last().unwrap().ends_with("Job j19 failed"));
}

#[test]
fn job_supervisor_log_is_never_rotated_with_a_max_size_of_0() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("job_supervisor.log");
    let log = JobLog::new(&file, 0, 1);

    for index in 0..20 {
        log.error(&format!("Job j{index} failed")).unwrap();
    }

    assert_eq!(log_files(folder.path()), std::slice::from_ref(&file));
    let text = std::fs::read_to_string(file).unwrap();
    assert_eq!(text.lines().count(), 20);
}
