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

//! What a file is.

use chrono::{DateTime, Utc};

use crate::services::accounts::OpenProject;

/// A circuit of a project, without its content.
#[derive(Debug, Clone)]
pub struct File {
    pub id: String,
    pub project_id: String,
    /// With its folders, as `bell/pair.qasm`.
    pub path: String,
    /// The length of its content.
    pub bytes: i64,
    /// How many changes its content has had.
    pub revision: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A file with its content.
#[derive(Debug, Clone)]
pub struct OpenFile {
    pub file: File,
    pub content: String,
}

/// A file to be.
#[derive(Debug)]
pub struct NewFile<'a> {
    pub project: &'a OpenProject,
    pub user_id: &'a str,
    pub path: &'a str,
    pub content: &'a str,
}
