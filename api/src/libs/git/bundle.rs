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

//! A repository in one file: a few lines on its branches, and a pack.
//!
//! <https://git-scm.com/docs/gitformat-bundle> has the format.

use super::GitError;
use super::object::ObjectId;
use super::pack::{read_pack, write_pack};
use super::repository::Repository;

const FIRST_LINES: [&str; 2] = ["# v2 git bundle", "# v3 git bundle"];
const BRANCH: &str = "refs/heads/main";

/// Writes a repository with one branch, `main`, which ends in `head`.
///
/// # Errors
///
/// Fails if it has more objects than a bundle can have.
pub fn write_bundle(repository: &Repository, head: ObjectId) -> std::io::Result<Vec<u8>> {
    let first_line = FIRST_LINES[0];
    let mut bundle = format!("{first_line}\n{head} {BRANCH}\n{head} HEAD\n\n").into_bytes();
    bundle.extend(write_pack(&repository.objects)?);
    Ok(bundle)
}

/// Reads a repository, and the commit that its branch ends in: the one that was in use, or `main`, or `master`, or any.
///
/// # Errors
///
/// Fails if the bytes are no bundle, if a part of the history is not there, or if the objects have more than `max_bytes`.
pub fn read_bundle(
    mut bundle: &[u8],
    max_bytes: usize,
) -> Result<(Repository, ObjectId), GitError> {
    let first_line = take_line(&mut bundle).ok_or(GitError::NoBundle)?;
    if !FIRST_LINES.contains(&first_line) {
        return Err(GitError::NoBundle);
    }
    let mut heads = Vec::new();
    loop {
        let line = take_line(&mut bundle).ok_or(GitError::Damaged)?;
        if line.is_empty() {
            break;
        }
        // What one needs to have already, or how some of it was left out.
        if line.starts_with('-') || line.starts_with("@filter") {
            return Err(GitError::Incomplete);
        }
        if !line.starts_with('@') {
            let (id, name) = line.split_once(' ').ok_or(GitError::Damaged)?;
            heads.push((name, ObjectId::from_hex(id)?));
        }
    }
    let objects = read_pack(bundle, max_bytes)?;
    let head = choose_head(&heads).ok_or(GitError::Incomplete)?;
    Ok((Repository { objects }, head))
}

/// Takes the next line, without its end.
fn take_line<'a>(bytes: &mut &'a [u8]) -> Option<&'a str> {
    let end = bytes.iter().position(|&byte| byte == b'\n')?;
    let line = str::from_utf8(&bytes[..end]).ok()?;
    *bytes = &bytes[end + 1..];
    Some(line)
}

/// Chooses the branch to read.
fn choose_head(heads: &[(&str, ObjectId)]) -> Option<ObjectId> {
    for wanted in ["HEAD", BRANCH, "refs/heads/master", "refs/heads/"] {
        let found = heads.iter().find(|(name, _)| {
            let is_any = wanted.ends_with('/');
            *name == wanted || (is_any && name.starts_with(wanted))
        });
        if let Some((_, id)) = found {
            return Some(*id);
        }
    }
    None
}
