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

//! The history of a folder.

use std::collections::BTreeMap;

use super::GitError;
use super::commit::Commit;
use super::object::{Kind, Object, ObjectId};
use super::tree::{Entry, EntryKind, read_tree, write_tree};

/// How long a path may be, in bytes, to be found.
const MAX_PATH: usize = 1024;

/// The objects of a repository, by their ids.
#[derive(Debug, Default)]
pub struct Repository {
    pub(super) objects: BTreeMap<ObjectId, Object>,
}

/// Bounds how much of folders is read, as a small repository can name the same folder again and again.
#[derive(Debug)]
pub struct Walk {
    /// How many bytes more there may be, in the folders and in the paths of what is in them.
    pub left: usize,
    /// How many files a folder may have with those below it.
    pub max_files: usize,
}

impl Walk {
    /// Counts bytes that were read.
    fn count(&mut self, bytes: usize) -> Result<(), GitError> {
        self.left = self.left.checked_sub(bytes).ok_or(GitError::TooLarge)?;
        Ok(())
    }
}

impl Repository {
    /// Adds the content of a file.
    pub fn add_file(&mut self, content: &str) -> ObjectId {
        self.add(Kind::Blob, content.as_bytes().to_vec())
    }

    /// Adds a folder with files, which are given by their paths in it.
    pub fn add_folder(&mut self, files: &BTreeMap<String, ObjectId>) -> ObjectId {
        let mut entries = Vec::new();
        let mut folders: BTreeMap<&str, BTreeMap<String, ObjectId>> = BTreeMap::new();
        for (path, &id) in files {
            if let Some((folder, rest)) = path.split_once('/') {
                let below = folders.entry(folder).or_default();
                below.insert(rest.to_owned(), id);
            } else {
                entries.push(Entry {
                    kind: EntryKind::File,
                    name: path.clone(),
                    id,
                });
            }
        }
        for (name, files) in folders {
            entries.push(Entry {
                kind: EntryKind::Tree,
                name: name.to_owned(),
                id: self.add_folder(&files),
            });
        }
        self.add(Kind::Tree, write_tree(entries))
    }

    /// Adds a commit.
    pub fn add_commit(&mut self, commit: &Commit) -> ObjectId {
        self.add(Kind::Commit, commit.write())
    }

    /// Lists a commit and those before it, the oldest first. Of a branch that was merged only the merge is there.
    ///
    /// # Errors
    ///
    /// Fails if one is missing or damaged.
    pub fn list_history(&self, head: ObjectId) -> Result<Vec<Commit>, GitError> {
        let mut commits = Vec::new();
        let mut next = Some(head);
        while let Some(id) = next {
            let commit = Commit::read(self.find(id, Kind::Commit)?)?;
            next = commit.parents.first().copied();
            commits.push(commit);
        }
        commits.reverse();
        Ok(commits)
    }

    /// Finds the files of a folder, and of those below it, whose names end in `suffix`, by their paths. One whose path is
    /// longer than anybody's is left out.
    ///
    /// # Errors
    ///
    /// Fails if a folder is missing or damaged, or if the walk gets too long.
    pub fn find_files(
        &self,
        tree: ObjectId,
        suffix: &str,
        walk: &mut Walk,
    ) -> Result<BTreeMap<String, ObjectId>, GitError> {
        let mut files = BTreeMap::new();
        let mut folders = vec![(String::new(), tree)];
        while let Some((folder, id)) = folders.pop() {
            let content = self.find(id, Kind::Tree)?;
            walk.count(content.len())?;
            for Entry { kind, name, id } in read_tree(content)? {
                let length = folder.len() + name.len();
                if length > MAX_PATH {
                    continue;
                }
                walk.count(length)?;
                match kind {
                    EntryKind::Tree => folders.push((format!("{folder}{name}/"), id)),
                    EntryKind::File if name.ends_with(suffix) => {
                        files.insert(format!("{folder}{name}"), id);
                    }
                    EntryKind::File | EntryKind::Other => {}
                }
            }
            if files.len() > walk.max_files {
                return Err(GitError::TooLarge);
            }
        }
        Ok(files)
    }

    /// Reads a file, if it is a text.
    ///
    /// # Errors
    ///
    /// Fails if the repository does not have it.
    pub fn read_file(&self, id: ObjectId) -> Result<Option<&str>, GitError> {
        Ok(str::from_utf8(self.find(id, Kind::Blob)?).ok())
    }

    /// Adds an object, unless it is there.
    fn add(&mut self, kind: Kind, content: Vec<u8>) -> ObjectId {
        let object = Object { kind, content };
        let id = object.compute_id();
        self.objects.entry(id).or_insert(object);
        id
    }

    /// Finds what is in an object.
    fn find(&self, id: ObjectId, kind: Kind) -> Result<&[u8], GitError> {
        match self.objects.get(&id) {
            Some(object) if object.kind == kind => Ok(&object.content),
            Some(_) => Err(GitError::Damaged),
            None => Err(GitError::Incomplete),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_in_a_folder_with_a_huge_name_are_left_out() {
        let mut repository = Repository::default();
        let id = repository.add_file("h q;");
        let folder = "a".repeat(1 << 20);
        let paths = (0..500).map(|index| (format!("{folder}/{index}.qasm"), id));
        let mut files: BTreeMap<_, _> = paths.collect();
        files.insert("bell.qasm".to_owned(), id);
        let tree = repository.add_folder(&files);

        let found = find(&repository, tree).unwrap();

        assert_eq!(found, BTreeMap::from([("bell.qasm".to_owned(), id)]));
    }

    #[test]
    fn a_folder_that_is_named_again_and_again_ends_the_walk() {
        let mut repository = Repository::default();
        let mut id = repository.add_folder(&BTreeMap::new());
        for _ in 0..40 {
            let entries = ["a", "b"].map(|name| Entry {
                kind: EntryKind::Tree,
                name: name.to_owned(),
                id,
            });
            id = repository.add(Kind::Tree, write_tree(entries.into()));
        }

        assert!(matches!(find(&repository, id), Err(GitError::TooLarge)));
    }

    /// Finds circuits, as a cloud does in a small bundle.
    fn find(
        repository: &Repository,
        tree: ObjectId,
    ) -> Result<BTreeMap<String, ObjectId>, GitError> {
        let mut walk = Walk {
            left: 1 << 22,
            max_files: 1000,
        };
        repository.find_files(tree, ".qasm", &mut walk)
    }
}
