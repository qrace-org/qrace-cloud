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

//! A folder of a repository.

use super::GitError;
use super::object::ObjectId;

const FILE_MODE: &str = "100644";
const PROGRAM_MODE: &str = "100755";
const TREE_MODE: &str = "40000";

/// What an entry of a folder is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Tree,
    /// A link or another repository.
    Other,
}

/// What is in a folder, by its name there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: EntryKind,
    pub name: String,
    pub id: ObjectId,
}

/// Writes a folder as git does, with its files and its folders.
pub fn write_tree(mut entries: Vec<Entry>) -> Vec<u8> {
    // Git sorts a folder as if its name ended in a slash.
    entries.sort_by_key(|entry| match entry.kind {
        EntryKind::Tree => format!("{}/", entry.name),
        _ => entry.name.clone(),
    });
    let mut content = Vec::new();
    for entry in entries {
        let mode = match entry.kind {
            EntryKind::Tree => TREE_MODE,
            _ => FILE_MODE,
        };
        content.extend_from_slice(format!("{mode} {}\0", entry.name).as_bytes());
        content.extend_from_slice(&entry.id.0);
    }
    content
}

/// Reads a folder that git wrote. An entry whose name is no text is left out.
pub fn read_tree(mut content: &[u8]) -> Result<Vec<Entry>, GitError> {
    let mut entries = Vec::new();
    while !content.is_empty() {
        let end = content.iter().position(|&byte| byte == 0);
        let (head, rest) = content.split_at(end.ok_or(GitError::Damaged)?);
        let (id, rest) = rest[1..].split_at_checked(20).ok_or(GitError::Damaged)?;
        content = rest;
        let Ok(head) = str::from_utf8(head) else {
            continue;
        };
        let (mode, name) = head.split_once(' ').ok_or(GitError::Damaged)?;
        entries.push(Entry {
            kind: match mode {
                FILE_MODE | PROGRAM_MODE => EntryKind::File,
                TREE_MODE => EntryKind::Tree,
                _ => EntryKind::Other,
            },
            name: name.to_owned(),
            id: ObjectId::from_bytes(id)?,
        });
    }
    Ok(entries)
}
