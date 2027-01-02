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

//! Git repositories in one file: the bundles that `git bundle create` writes and `git clone` reads.
//!
//! A repository is a set of objects, each named by the hash of what is in it. A commit names its tree and the commits before it,
//! a tree is a folder that names its files and the trees below it, and a blob is the content of a file.

mod bundle;
mod commit;
mod object;
mod pack;
mod repository;
mod tree;

pub use bundle::{read_bundle, write_bundle};
pub use commit::Commit;
pub use object::ObjectId;
pub use repository::{Repository, Walk};

/// Why a bundle cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GitError {
    #[error("the file is no git bundle")]
    NoBundle,
    #[error("the git bundle is damaged")]
    Damaged,
    #[error(
        "the git bundle does not have the whole history: make it with git bundle create files.bundle --all"
    )]
    Incomplete,
    #[error("the git bundle is too large")]
    TooLarge,
}
