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

//! The files of a project and their versions as a git repository, for a computer with git, and back.

use std::collections::BTreeMap;

use chrono::{DateTime, TimeDelta, Utc};

use super::check::check_circuit;
use super::file::OpenFile;
use super::path::SUFFIX;
use super::store::{MAX_FILES, check_content, unify_line_ends};
use super::versions::OpenVersion;
use crate::libs::git::{Commit, GitError, ObjectId, Repository, Walk, read_bundle, write_bundle};

/// How much there may be to unpack, in bytes, so that a small file does not become a huge one here.
const MAX_BYTES: usize = 64 << 20;
/// The bytes that a folder has for each thing in it beside its name, at most.
const ENTRY_BYTES: usize = 30;
/// The bytes of a commit itself, at most.
const COMMIT_BYTES: usize = 1000;
const MAX_MESSAGE: usize = 200;
/// Who made what is no version yet, and the versions of those who are gone.
const NO_AUTHOR: &str = "qrace-cloud";

/// A file with what it was before, from elsewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastFile {
    pub path: String,
    pub content: String,
    /// The oldest first.
    pub versions: Vec<PastVersion>,
}

/// What a file was at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastVersion {
    pub content: String,
    pub message: String,
    pub created_at: DateTime<Utc>,
}

/// Writes files as a git bundle, with a commit for each of their versions, which are given the oldest first. If there are too
/// many, the oldest are left out. What has changed since the last version is the last commit.
///
/// # Errors
///
/// Fails if they are too many for a bundle.
pub fn write_history(files: &[OpenFile], versions: &[OpenVersion]) -> std::io::Result<Vec<u8>> {
    let paths: BTreeMap<&str, &str> = files
        .iter()
        .map(|open| (open.file.id.as_str(), open.file.path.as_str()))
        .collect();
    let mut history = History::default();
    for OpenVersion { version, content } in &versions[find_first_kept(files, versions)..] {
        let Some(path) = paths.get(version.file_id.as_str()) else {
            continue;
        };
        let message = match version.message.as_str() {
            "" => format!("Change {path}"),
            message => message.to_owned(),
        };
        let id = history.repository.add_file(content);
        history.files.insert((*path).to_owned(), id);
        // A repository is soon where everyone can read it, so the whole email is not in it.
        let author = version
            .author
            .as_deref()
            .and_then(|email| email.split('@').next());
        history.commit(author.unwrap_or(NO_AUTHOR), version.created_at, message);
    }

    let mut current = BTreeMap::new();
    for OpenFile { file, content } in files {
        current.insert(file.path.clone(), history.repository.add_file(content));
    }
    if current != history.files || history.head.is_none() {
        history.files = current;
        let time = files.iter().map(|open| open.file.updated_at).max();
        let message = "Change what has no version yet".to_owned();
        history.commit(NO_AUTHOR, time.unwrap_or_default(), message);
    }
    let head = history.head.expect("one commit at least");
    write_bundle(&history.repository, head)
}

/// Reads the circuits of a git bundle, each with a version for every commit that changed it. A version that is no circuit is
/// left out, as is what a file was before it had its name.
///
/// # Errors
///
/// Fails if the bytes are no whole bundle, or if too much is in it.
pub fn read_history(bundle: &[u8]) -> Result<Vec<PastFile>, GitError> {
    let (repository, head) = read_bundle(bundle, MAX_BYTES)?;
    let commits = repository.list_history(head)?;
    let mut walk = Walk {
        left: MAX_BYTES,
        max_files: MAX_FILES,
    };
    let mut tree = None;
    let mut files = BTreeMap::new();
    let mut changes: BTreeMap<String, Vec<(ObjectId, usize)>> = BTreeMap::new();
    for (index, commit) in commits.iter().enumerate() {
        if tree == Some(commit.tree) {
            continue;
        }
        tree = Some(commit.tree);
        let before = files;
        files = repository.find_files(commit.tree, SUFFIX, &mut walk)?;
        for (path, id) in &files {
            if before.get(path) != Some(id) {
                let changes = changes.entry(path.clone()).or_default();
                changes.push((*id, index));
            }
        }
    }

    let mut left = MAX_BYTES;
    let mut past_files = Vec::new();
    for (path, id) in files {
        let mut versions = Vec::new();
        for (id, index) in changes.remove(&path).unwrap_or_default() {
            let content = repository.read_file(id)?.unwrap_or_default();
            left = left.checked_sub(content.len()).ok_or(GitError::TooLarge)?;
            let content = unify_line_ends(content);
            if check_content(&content).is_ok() && check_circuit(&content).is_ok() {
                versions.push(PastVersion {
                    content,
                    message: shorten_message(&commits[index].message),
                    created_at: commits[index].time,
                });
            }
        }
        put_in_order(&mut versions);
        past_files.push(PastFile {
            path,
            // What is no text is refused when the file is made.
            content: repository.read_file(id)?.unwrap_or("\0").to_owned(),
            versions,
        });
    }
    Ok(past_files)
}

/// A repository that grows by a commit at a time.
#[derive(Default)]
struct History {
    repository: Repository,
    files: BTreeMap<String, ObjectId>,
    head: Option<ObjectId>,
}

impl History {
    /// Commits the files as they are.
    fn commit(&mut self, author: &str, time: DateTime<Utc>, message: String) {
        let commit = Commit {
            tree: self.repository.add_folder(&self.files),
            parents: self.head.into_iter().collect(),
            author: author.to_owned(),
            time,
            message,
        };
        self.head = Some(self.repository.add_commit(&commit));
    }
}

/// Finds the first version that has room in a bundle with the files and with all versions that come after it, so that
/// [`read_history`] takes the bundle again.
fn find_first_kept(files: &[OpenFile], versions: &[OpenVersion]) -> usize {
    let paths = files.iter().map(|open| count_path_bytes(&open.file.path));
    let commit_bytes = COMMIT_BYTES + paths.sum::<usize>();
    let file_bytes: usize = files.iter().map(|open| open.content.len()).sum();
    let mut left = MAX_BYTES.saturating_sub(file_bytes + commit_bytes);
    for (index, version) in versions.iter().enumerate().rev() {
        match left.checked_sub(version.content.len() + commit_bytes) {
            Some(rest) => left = rest,
            None => return index + 1,
        }
    }
    0
}

/// The bytes that the path of a file takes in every commit: in its folders, and as [`Walk`] counts it.
fn count_path_bytes(path: &str) -> usize {
    let (mut length, mut bytes) = (0, 0);
    for name in path.split('/') {
        length += name.len() + 1;
        bytes += ENTRY_BYTES + name.len() + length;
    }
    bytes
}

/// The first line of a message, as far as a version has room for it.
fn shorten_message(message: &str) -> String {
    let line = message.lines().next().unwrap_or_default();
    let letters = line.chars().filter(|letter| !letter.is_control());
    letters.take(MAX_MESSAGE).collect()
}

/// Has each version be from before the next one, and none from the future, whatever the clocks said that they are from.
fn put_in_order(versions: &mut [PastVersion]) {
    let mut end = Utc::now();
    for version in versions.iter_mut().rev() {
        version.created_at = version.created_at.min(end);
        end = version.created_at - TimeDelta::milliseconds(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::files::{File, Version};

    #[test]
    fn a_history_with_no_room_for_all_loses_its_oldest_and_is_read_again() {
        let files: Vec<_> = (0..300).map(make_file).collect();
        let versions: Vec<_> = (0..1500)
            .map(|number| make_version(&files[number % 300], number))
            .collect();

        let bundle = write_history(&files, &versions).unwrap();
        let read = read_history(&bundle).unwrap();

        let kept: Vec<_> = read.iter().flat_map(|past| &past.versions).collect();
        assert_eq!(read.len(), 300);
        assert!(kept.iter().any(|version| version.message == "1499"));
        assert!(!kept.iter().any(|version| version.message == "0"));
    }

    fn make_file(number: usize) -> OpenFile {
        let file = File {
            id: number.to_string(),
            project_id: "1".to_owned(),
            path: format!(
                "{}/{number}.qasm",
                "folder/".repeat(12).trim_end_matches('/')
            ),
            bytes: 0,
            revision: 0,
            created_at: DateTime::UNIX_EPOCH,
            updated_at: DateTime::UNIX_EPOCH,
        };
        OpenFile {
            file,
            content: String::new(),
        }
    }

    /// A version whose message is its number.
    fn make_version(open: &OpenFile, number: usize) -> OpenVersion {
        let version = Version {
            id: number.to_string(),
            file_id: open.file.id.clone(),
            project_id: "1".to_owned(),
            bytes: 0,
            message: number.to_string(),
            author: None,
            created_at: DateTime::UNIX_EPOCH + TimeDelta::seconds(number.try_into().unwrap()),
        };
        OpenVersion {
            version,
            content: format!("// {number}\n"),
        }
    }
}
