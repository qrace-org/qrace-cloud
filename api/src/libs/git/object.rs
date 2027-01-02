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

//! What a repository is made of.

use std::fmt;

use sha1::{Digest, Sha1};

use super::GitError;

const ID_LENGTH: usize = 20;

/// The name of an object, which is the hash of what is in it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(pub [u8; ID_LENGTH]);

/// What an object is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Commit,
    Tree,
    Blob,
    Tag,
}

/// A part of a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    pub kind: Kind,
    pub content: Vec<u8>,
}

impl ObjectId {
    /// Reads an id from its 20 bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, GitError> {
        bytes.try_into().map(Self).map_err(|_| GitError::Damaged)
    }

    /// Reads an id from its 40 digits.
    pub fn from_hex(digits: &str) -> Result<Self, GitError> {
        if digits.len() != 2 * ID_LENGTH || !digits.is_ascii() {
            return Err(GitError::Damaged);
        }
        let mut bytes = [0; ID_LENGTH];
        for (index, byte) in bytes.iter_mut().enumerate() {
            let pair = &digits[2 * index..2 * index + 2];
            *byte = u8::from_str_radix(pair, 16).map_err(|_| GitError::Damaged)?;
        }
        Ok(Self(bytes))
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for ObjectId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ObjectId({self})")
    }
}

impl Object {
    /// The name of the object.
    pub fn compute_id(&self) -> ObjectId {
        let kind = match self.kind {
            Kind::Commit => "commit",
            Kind::Tree => "tree",
            Kind::Blob => "blob",
            Kind::Tag => "tag",
        };
        let mut hash = Sha1::new();
        hash.update(format!("{kind} {}\0", self.content.len()));
        hash.update(&self.content);
        ObjectId(hash.finalize().into())
    }
}
