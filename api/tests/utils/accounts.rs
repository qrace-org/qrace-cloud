// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Accounts in a database of their own.

use qrace_cloud::libs::db::Db;
use qrace_cloud::services::accounts::{Identity, Project, Projects, User, Users};

use crate::utils::database::TestDatabase;

/// The accounts of one test.
pub struct Accounts {
    pub db: Db,
    pub users: Users,
    pub projects: Projects,
    _database: TestDatabase,
}

impl Accounts {
    pub async fn create() -> Self {
        let database = TestDatabase::create().await;
        let db = Db::connect(&database.url).await.unwrap();
        Self {
            users: Users::new(db.clone()),
            projects: Projects::new(db.clone()),
            db,
            _database: database,
        }
    }

    /// Signs in someone new.
    pub async fn add_user(&self, email: &str) -> User {
        self.users
            .sign_in(&get_identity("university", email), false)
            .await
            .unwrap()
    }

    /// Creates a project of a user with a minute on the devices.
    pub async fn add_project(&self, name: &str, owner: &User) -> Project {
        self.projects
            .create(name, "", &owner.id, 60.0)
            .await
            .unwrap()
    }
}

/// Someone whom a provider knows by their email's first part.
pub fn get_identity(provider: &str, email: &str) -> Identity {
    let subject = email.split('@').next().unwrap_or_default().to_lowercase();
    Identity {
        provider: provider.to_owned(),
        subject,
        email: email.to_owned(),
    }
}
