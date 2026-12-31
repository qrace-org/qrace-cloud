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
// that they have been altered from the originals.

//! What the cloud is told of the jobs: each change it should see

use serde::Serialize;

use crate::libs::cloud::{CloudClient, Event, send_event};
use crate::libs::db::{Db, DbError};
use crate::services::access::clients::is_client_user;
use crate::services::jobs::Job;

/// The event that tells the cloud of a job's change
// borrows the job while the event is written out, hence `'j`
#[derive(Serialize)]
struct JobUpdated<'j> {
    id: String,
    name: &'static str,
    data: &'j Job,
}

impl Event for JobUpdated<'_> {
    fn id(&self) -> &str {
        &self.id
    }

    fn name(&self) -> &'static str {
        self.name
    }
}

/// Sends the cloud the job, or keeps it for the cloud until the cloud can be reached, unless it is of a
/// registered client's user, whom the cloud does not know
pub async fn send(db: &Db, cloud: Option<&CloudClient>, job: &Job) -> Result<(), DbError> {
    if job.user_id.as_deref().is_some_and(is_client_user) {
        return Ok(());
    }
    let event = JobUpdated {
        id: uuid::Uuid::new_v4().to_string(),
        name: "job_updated",
        data: job,
    };
    send_event(db, cloud, &event).await
}
