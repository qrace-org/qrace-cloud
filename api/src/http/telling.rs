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

//! The words of what the cloud tells its users.

use chrono::{TimeDelta, Utc};

use super::Shared;
use crate::error::ApiError;
use crate::services::accounts::{Project, Request, RequestStatus, Wish};
use crate::services::notices::{NewNotice, NoticeKind, Severity};

/// How often a day a user is told of projects that they are in, or are in no longer.
const MAX_MEMBERSHIP_NOTICES: i64 = 10;

impl Shared {
    /// Logs that people were not told. What they were to be told of is done all the same, and stays so.
    pub fn log_untold(told: Result<(), ApiError>) {
        if let Err(error) = told {
            tracing::error!("people were not told what concerns them: {error}");
        }
    }

    /// Tells those who decide on a request that someone asks.
    pub async fn tell_of_request(&self, request: &Request) -> Result<(), ApiError> {
        let title = format!("Someone asks for {}", describe(request));
        let body = format!(
            "{} asks for {}:\n\n{}",
            request.email,
            describe(request),
            request.reason
        );
        let notice = NewNotice {
            request_id: Some(&request.id),
            ..NewNotice::new(NoticeKind::Request, Severity::Info, &title, &body)
        };
        for decider in self.requests.list_deciders(request).await? {
            self.notices.tell(&decider, &notice).await?;
        }
        Ok(())
    }

    /// Tells the one who asked what is decided, and the others who might have decided nothing more.
    pub async fn tell_of_decision(&self, request: &Request) -> Result<(), ApiError> {
        self.notices.delete_of_request(&request.id).await?;
        let (word, severity) = match request.status {
            RequestStatus::Granted => ("granted", Severity::Info),
            _ => ("declined", Severity::Warning),
        };
        let title = format!("Your request is {word}");
        let mut body = format!("You asked for {}, and it is {word}", describe(request));
        match request.granted_qpu_seconds {
            Some(seconds) if request.wish.qpu_seconds() != Some(seconds) => {
                body = format!("{body}, with {seconds} seconds.");
            }
            _ => body.push('.'),
        }
        if let Some(answer) = request.answer.as_ref().filter(|answer| !answer.is_empty()) {
            body = format!("{body}\n\n{answer}");
        }
        let notice = NewNotice {
            request_id: Some(&request.id),
            ..NewNotice::new(NoticeKind::Decision, severity, &title, &body)
        };
        self.notices.tell(&request.user_id, &notice).await?;
        Ok(())
    }

    /// Tells a user that they are in a project now.
    pub async fn tell_of_joining(&self, user_id: &str, project: &Project) -> Result<(), ApiError> {
        let title = format!("You are in {}", project.name);
        let body = "You can make a token for the project now, and run its jobs.";
        self.tell_of_membership(user_id, &title, body).await
    }

    /// Tells a user that they are in a project no longer.
    pub async fn tell_of_leaving(&self, user_id: &str, project: &Project) -> Result<(), ApiError> {
        let title = format!("You are no longer in {}", project.name);
        let body = "The tokens that you had for the project no longer work.";
        self.tell_of_membership(user_id, &title, body).await
    }

    /// Tells a user that a project is theirs now.
    pub async fn tell_of_owning(&self, project: &Project) -> Result<(), ApiError> {
        let title = format!("{} is yours", project.name);
        let body = "You own the project now, and decide who is in it.";
        self.tell_of_membership(&project.owner_id, &title, body)
            .await
    }

    /// Tells the owners of the projects that run out of time.
    pub async fn tell_of_time(&self) -> Result<(), ApiError> {
        let low = self.config.accounts.low_qpu_seconds;
        for project in self.projects.find_running_out(low).await? {
            let (title, body, severity) = if project.qpu_seconds > 0.0 {
                (
                    format!("{} has little time left", project.name),
                    format!(
                        "It has {:.1} seconds left on the devices.",
                        project.qpu_seconds
                    ),
                    Severity::Warning,
                )
            } else {
                (
                    format!("{} has no time left", project.name),
                    "Its jobs are refused until it gets more.".to_owned(),
                    Severity::Critical,
                )
            };
            let notice = NewNotice::new(NoticeKind::Time, severity, &title, &body);
            self.notices.tell(&project.owner_id, &notice).await?;
        }
        Ok(())
    }

    /// Tells a user of a change to their place in a project, but not more often than someone changes it in earnest.
    async fn tell_of_membership(
        &self,
        user_id: &str,
        title: &str,
        body: &str,
    ) -> Result<(), ApiError> {
        let kind = NoticeKind::Membership;
        let a_day_ago = Utc::now() - TimeDelta::days(1);
        if self.notices.count(user_id, kind, a_day_ago).await? >= MAX_MEMBERSHIP_NOTICES {
            return Ok(());
        }
        let notice = NewNotice::new(kind, Severity::Info, title, body);
        self.notices.tell(user_id, &notice).await?;
        Ok(())
    }
}

/// What a request asks for, to go on with after "asks for".
fn describe(request: &Request) -> String {
    let name = &request.project_name;
    match &request.wish {
        Wish::NewProject { qpu_seconds, .. } => {
            format!("a new project, {name}, with {qpu_seconds} seconds on the devices")
        }
        Wish::Time { qpu_seconds, .. } => {
            format!("{qpu_seconds} more seconds on the devices for {name}")
        }
        Wish::Pulses { .. } => format!("leave to send pulses in the jobs of {name}"),
        Wish::Membership { .. } => format!("a place in {name}"),
    }
}
