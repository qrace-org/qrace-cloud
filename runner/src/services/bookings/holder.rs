// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating

//! Whose jobs go first in a booking

/// The user or the project that a booking is for
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Holder {
    User(String),
    /// all its members, with the jobs that they run for it
    Project(String),
}

impl Holder {
    /// The user of a job, and the project that it is for, where they are known
    pub fn list_of_job(user_id: Option<&str>, project_id: Option<&str>) -> Vec<Self> {
        let user = user_id.map(|id| Self::User(id.to_owned()));
        let project = project_id.map(|id| Self::Project(id.to_owned()));
        user.into_iter().chain(project).collect()
    }

    /// The column of the table of jobs that has the id of who it is, and the id
    pub(crate) fn get_job_column(&self) -> (&'static str, &str) {
        match self {
            Self::User(id) => ("user_id", id),
            Self::Project(id) => ("project_id", id),
        }
    }
}
