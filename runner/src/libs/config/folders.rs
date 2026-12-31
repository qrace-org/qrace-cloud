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

//! The folders a device keeps its jobs' files in

use std::fs;
use std::net::UdpSocket;
use std::path::{Path, PathBuf};

use crate::libs::config::{ConfigError, DeviceSettings};

/// Creates the folders of the device that are missing
pub fn create_device_folders(settings: &DeviceSettings) -> Result<(), ConfigError> {
    for folder in [
        settings.executor_data_dir(),
        settings.preprocessed_job_pool(),
        settings.job_upload_pool(),
        settings.log_file_pool(),
    ] {
        fs::create_dir_all(&folder).map_err(|error| ConfigError::io(&folder, error))?;
    }
    Ok(())
}

/// Wakes the device's waiting workers of the kind, `heavy` or `light`, by a datagram to
/// the port each has written in the device's folders; a busy one looks for work when done
pub fn wake_workers(settings: &DeviceSettings, kind: &str) {
    let Ok(entries) = fs::read_dir(settings.wakeups_dir()) else {
        return;
    };
    let prefix = format!("{kind}-");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(&prefix) || !name.ends_with(".port") {
            continue;
        }
        // a file half written, or deleted meanwhile, costs that worker its wait's timeout
        let port = read_port(&entry.path());
        if let Some(port) = port
            && let Ok(sender) = UdpSocket::bind("127.0.0.1:0")
        {
            let _ = sender.send_to(&[], ("127.0.0.1", port));
        }
    }
}

/// Deletes the files the device keeps of the job: its upload, its preprocessed
/// experiments, its results, and its experiments' folder in the executor's data, those
/// that there are
pub fn delete_job_files(
    settings: &DeviceSettings,
    job_id: &str,
    experiment_folder: Option<&Path>,
) -> std::io::Result<()> {
    for file in list_job_files(settings, job_id) {
        match fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    if let Some(folder) = experiment_folder {
        remove_experiment_folder(settings, folder);
    }
    Ok(())
}

/// The port a waiting worker's file gives
fn read_port(file: &Path) -> Option<u16> {
    let text = fs::read_to_string(file).ok()?;
    text.trim().parse().ok()
}

/// The files the device may keep of the job
fn list_job_files(settings: &DeviceSettings, job_id: &str) -> [PathBuf; 5] {
    let preprocessed = settings.preprocessed_job_pool();
    [
        settings.job_upload_pool().join(job_id),
        preprocessed.join(format!("{job_id}-expt-metadata.json")),
        // the Python backend's, which may have preprocessed the job before an upgrade
        preprocessed.join(format!("{job_id}-expt-metadata.pickle")),
        settings.log_file_pool().join(format!("{job_id}.npz")),
        // the Python backend's results
        settings.log_file_pool().join(format!("{job_id}.hdf5")),
    ]
}

/// Removes the folder, only if inside the executor's data, whatever the job's row says
fn remove_experiment_folder(settings: &DeviceSettings, folder: &Path) {
    if let Ok(folder) = folder.canonicalize()
        && let Ok(data) = settings.executor_data_dir().canonicalize()
        && folder.starts_with(data)
    {
        let _ = fs::remove_dir_all(folder);
    }
}
