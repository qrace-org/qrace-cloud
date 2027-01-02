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

//! Files for someone's own computer.

use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::result::ZipResult;
use zip::write::SimpleFileOptions;

use super::file::OpenFile;

/// Writes the files that are in a folder as a `.zip`, in which they are in that folder and not in those above it.
///
/// # Errors
///
/// Fails if they are too many or too large for one.
pub fn write_archive(files: &[OpenFile], folder: &str) -> ZipResult<Vec<u8>> {
    let above = folder.rfind('/').map_or(0, |end| end + 1);
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for open in files {
        archive.start_file(&open.file.path[above..], SimpleFileOptions::default())?;
        archive.write_all(open.content.as_bytes())?;
    }
    Ok(archive.finish()?.into_inner())
}
