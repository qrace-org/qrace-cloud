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

//! Which paths a file and a folder may have.

use super::error::FileError;

/// What the name of every file ends in.
pub const SUFFIX: &str = ".qasm";
/// The longest path, in letters.
const MAX_LENGTH: usize = 200;
/// What Windows allows in no name. A folder that is downloaded may end there.
const FORBIDDEN: [char; 8] = ['\\', ':', '*', '?', '"', '<', '>', '|'];

/// Refuses what is no path of a file.
pub fn check_file_path(path: &str) -> Result<(), FileError> {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    if !name.ends_with(SUFFIX) || name == SUFFIX {
        return Err(FileError::Invalid(format!(
            "the name of a file ends in {SUFFIX}"
        )));
    }
    if path.chars().count() > MAX_LENGTH {
        return Err(FileError::Invalid(format!(
            "the path of a file has at most {MAX_LENGTH} letters"
        )));
    }
    check_name(name)?;
    if folder.is_empty() && !path.starts_with('/') {
        return Ok(());
    }
    check_folder_path(folder)
}

/// Refuses what is no path of a folder.
pub fn check_folder_path(path: &str) -> Result<(), FileError> {
    for name in path.split('/') {
        check_name(name)?;
        // Or a file and a folder could have the same path.
        if name.ends_with(SUFFIX) {
            return Err(FileError::Invalid(format!(
                "the name of a folder does not end in {SUFFIX}"
            )));
        }
    }
    Ok(())
}

/// Refuses a name that a folder on someone's computer could not have, or that leads out of it.
fn check_name(name: &str) -> Result<(), FileError> {
    let is_forbidden = |letter: char| letter.is_control() || FORBIDDEN.contains(&letter);
    if name.is_empty() || name.trim() != name || name.chars().all(|letter| letter == '.') {
        return Err(FileError::Invalid(format!(
            "{name:?} is no name of a file or folder"
        )));
    }
    // It is where git keeps what it knows of a folder.
    if name.eq_ignore_ascii_case(".git") {
        return Err(FileError::Invalid(format!("{name:?} is git's own")));
    }
    if name.contains(is_forbidden) {
        return Err(FileError::Invalid(format!(
            "{name:?} has a character that no name of a file or folder has"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_may_be_in_folders() {
        for path in ["bell.qasm", "pairs/bell.qasm", "a/b c/Zustand ψ.qasm"] {
            assert!(check_file_path(path).is_ok(), "{path}");
        }
    }

    #[test]
    fn a_path_that_leads_elsewhere_or_is_no_circuit_is_refused() {
        let long = format!("{}.qasm", "a".repeat(200));
        for path in [
            "",
            ".qasm",
            "bell.py",
            "bell.qasm.exe",
            "/bell.qasm",
            "../bell.qasm",
            "a/../bell.qasm",
            "a//bell.qasm",
            " bell.qasm",
            "a\\bell.qasm",
            "a\0.qasm",
            "pairs.qasm/bell.qasm",
            &long,
        ] {
            assert!(check_file_path(path).is_err(), "{path}");
        }
    }
}
