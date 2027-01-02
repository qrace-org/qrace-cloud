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

//! A state of a repository.

use chrono::{DateTime, Utc};

use super::GitError;
use super::object::ObjectId;

/// What the files of a repository were at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// The folder that all its files are in.
    pub tree: ObjectId,
    /// The commits before it: none at the start, and several where branches come together.
    pub parents: Vec<ObjectId>,
    /// The name of who made it, without an email. Empty when it is read, as nobody asks for it.
    pub author: String,
    pub time: DateTime<Utc>,
    pub message: String,
}

impl Commit {
    /// Writes the commit as git does.
    pub(super) fn write(&self) -> Vec<u8> {
        let mut lines = vec![format!("tree {}", self.tree)];
        for parent in &self.parents {
            lines.push(format!("parent {parent}"));
        }
        // These would end the name.
        let name = self.author.replace(['<', '>', '\n', '\0'], "");
        let who = format!("{name} <> {} +0000", self.time.timestamp());
        lines.push(format!("author {who}"));
        lines.push(format!("committer {who}"));
        format!("{}\n\n{}\n", lines.join("\n"), self.message).into_bytes()
    }

    /// Reads a commit that git wrote.
    pub(super) fn read(content: &[u8]) -> Result<Self, GitError> {
        let text = String::from_utf8_lossy(content);
        let (head, message) = text.split_once("\n\n").unwrap_or((&text, ""));
        let mut tree = None;
        let mut parents = Vec::new();
        let mut time = None;
        for line in head.lines() {
            match line.split_once(' ') {
                Some(("tree", id)) => tree = Some(ObjectId::from_hex(id)?),
                Some(("parent", id)) => parents.push(ObjectId::from_hex(id)?),
                Some(("committer", who)) => time = read_time(who),
                // As its signature, which may have many lines.
                _ => {}
            }
        }
        Ok(Self {
            tree: tree.ok_or(GitError::Damaged)?,
            parents,
            author: String::new(),
            time: time.ok_or(GitError::Damaged)?,
            message: message.trim().to_owned(),
        })
    }
}

/// Reads the time in `Ada <ada@example.com> 1767225600 +0100`. What is after it is where that was.
fn read_time(who: &str) -> Option<DateTime<Utc>> {
    let seconds = who.rsplit(' ').nth(1)?.parse().ok()?;
    DateTime::from_timestamp(seconds, 0)
}
