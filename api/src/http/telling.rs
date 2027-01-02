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

use chrono::{DateTime, TimeDelta, Utc};

use super::Shared;
use crate::error::ApiError;
use crate::services::accounts::{Project, Request, RequestStatus, Wish};
use crate::services::devices::DeviceError;
use crate::services::notices::{NewNotice, NoticeKind, Severity};

/// How often a day a user is told of projects that they are in, or are in no longer.
const MAX_MEMBERSHIP_NOTICES: i64 = 10;
/// Why a booking for calibration is declined that nobody has decided on.
const UNDECIDED: &str = "Nobody approved it before it started.";

impl Shared {
    /// Logs that people were not told. What they were to be told of is done all the same, and stays so.
    pub fn log_untold(told: Result<(), ApiError>) {
        if let Err(error) = told {
            tracing::error!("people were not told what concerns them: {error}");
        }
    }

    /// Tells those who decide on a request that someone asks.
    pub async fn tell_of_request(&self, request: &Request) -> Result<(), ApiError> {
        let title = get_title(request);
        let mut body = format!("User: {}\n", request.email);
        if let Some(seconds) = request.wish.qpu_seconds() {
            body.push_str(&format!("Time: {}\n", format_seconds(seconds)));
        }
        if let Some(booking) = request.wish.booking() {
            body.push_str(&format_times(booking.starts_at, booking.ends_at));
        }
        body = format!("{body}\n{}", request.reason);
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
            RequestStatus::Granted => ("approved", Severity::Info),
            _ => ("rejected", Severity::Warning),
        };
        let title = format!("{} {word}", get_title(request));
        let time = request
            .granted_qpu_seconds
            .map(|seconds| format!("Time: {}", format_seconds(seconds)));
        let answer = request.answer.clone().filter(|answer| !answer.is_empty());
        let body = [time, answer].into_iter().flatten().collect::<Vec<_>>();
        let body = body.join("\n\n");
        let notice = NewNotice {
            request_id: Some(&request.id),
            ..NewNotice::new(NoticeKind::Decision, severity, &title, &body)
        };
        self.notices.tell(&request.user_id, &notice).await?;
        Ok(())
    }

    /// Declines the bookings for calibration that have started before anybody decided on them, and tells those who booked.
    pub async fn decline_undecided(&self) -> Result<(), ApiError> {
        for request in self.requests.decline_undecided(UNDECIDED).await? {
            if let Some(device) = request.wish.device() {
                self.watchers.tell_of_booking(device);
            }
            Self::log_untold(self.tell_of_decision(&request).await);
        }
        Ok(())
    }

    /// Tells a user that they may book a device for calibration now, or no longer.
    pub async fn tell_of_leave(
        &self,
        user_id: &str,
        device: &str,
        may_calibrate: bool,
    ) -> Result<(), ApiError> {
        let device = self.describe_device(device).await?;
        let (title, body, severity) = if may_calibrate {
            let body = "Each booking needs an approval.";
            (
                format!("You may book {device} for calibration"),
                body,
                Severity::Info,
            )
        } else {
            let title = format!("You may no longer book {device} for calibration");
            let body = "Your bookings for calibration are cancelled.";
            (title, body, Severity::Warning)
        };
        let notice = NewNotice::new(NoticeKind::Decision, severity, &title, body);
        self.notices.tell(user_id, &notice).await?;
        Ok(())
    }

    /// Tells a user that an administrator has cancelled their booking.
    pub async fn tell_of_cancelling(
        &self,
        user_id: &str,
        device: &str,
        starts_at: DateTime<Utc>,
        ends_at: DateTime<Utc>,
    ) -> Result<(), ApiError> {
        let device = self.describe_device(device).await?;
        let title = format!("Booking of {device} cancelled");
        let body = format_times(starts_at, ends_at);
        let notice = NewNotice::new(NoticeKind::Decision, Severity::Warning, &title, body.trim());
        self.notices.tell(user_id, &notice).await?;
        Ok(())
    }

    /// Tells a user that they are in a project now.
    pub async fn tell_of_joining(&self, user_id: &str, project: &Project) -> Result<(), ApiError> {
        let title = format!("Added to {}", project.name);
        let body = "You can create tokens for the project and run its jobs.";
        self.tell_of_membership(user_id, &title, body).await
    }

    /// Tells a user that they are in a project no longer.
    pub async fn tell_of_leaving(&self, user_id: &str, project: &Project) -> Result<(), ApiError> {
        let title = format!("Removed from {}", project.name);
        let body = "Your tokens for the project no longer work.";
        self.tell_of_membership(user_id, &title, body).await
    }

    /// Tells a user that a project is theirs now.
    pub async fn tell_of_owning(&self, project: &Project) -> Result<(), ApiError> {
        let title = format!("You own {}", project.name);
        let body = "You can add and remove its members.";
        self.tell_of_membership(&project.owner_id, &title, body)
            .await
    }

    /// Tells the members of a project, but for its owner, that it is encrypted now, or no longer.
    pub async fn tell_of_encryption(
        &self,
        project: &Project,
        is_encrypted: bool,
    ) -> Result<(), ApiError> {
        let (title, body) = if is_encrypted {
            (
                format!("{} is encrypted", project.name),
                "To open it, choose a passphrase if you have none, and compare codes with its owner. The tokens that you created before do not open it.",
            )
        } else {
            (
                format!("{} is no longer encrypted", project.name),
                "Whoever runs the cloud can read its files, jobs and results.",
            )
        };
        for member in self.projects.list_members(&project.id).await? {
            if member.id != project.owner_id {
                self.tell_of_membership(&member.id, &title, body).await?;
            }
        }
        Ok(())
    }

    /// Tells the new owner of a project that it is theirs and who asks to join it, and the one before them of that no more.
    pub async fn tell_of_transfer(&self, project: &Project) -> Result<(), ApiError> {
        self.tell_of_owning(project).await?;
        for request in self.requests.list_to_join(&project.id).await? {
            self.notices.delete_of_request(&request.id).await?;
            // The one before them may have added somebody without an answer to their request.
            let user_id = &request.user_id;
            if !self.projects.is_member(&project.id, user_id).await? {
                self.tell_of_request(&request).await?;
            }
        }
        Ok(())
    }

    /// Tells the owners of the projects that run out of time.
    pub async fn tell_of_time(&self) -> Result<(), ApiError> {
        let low = self.config.accounts.low_qpu_seconds;
        for project in self.projects.find_running_out(low).await? {
            let (title, body, severity) = if project.qpu_seconds > 0.0 {
                (
                    format!("{} has little time left", project.name),
                    format!("Time: {}", format_seconds(project.qpu_seconds)),
                    Severity::Warning,
                )
            } else {
                (
                    format!("{} has no time left", project.name),
                    "Its jobs are rejected until it gets more.".to_owned(),
                    Severity::Critical,
                )
            };
            let notice = NewNotice::new(NoticeKind::Time, severity, &title, &body);
            self.notices.tell(&project.owner_id, &notice).await?;
        }
        Ok(())
    }

    /// Writes the name of a device, and whether it is a digital twin. One that is gone has its name alone.
    async fn describe_device(&self, name: &str) -> Result<String, ApiError> {
        match self.devices.get(name, |_| false).await {
            Ok(device) => Ok(describe(name, device.properties.twin_of.is_some())),
            Err(DeviceError::NotFound(_)) => Ok(name.to_owned()),
            Err(error) => Err(error.into()),
        }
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

/// The name of a request, as the pages give it: "Time request for Notes".
fn get_title(request: &Request) -> String {
    let kind = match &request.wish {
        Wish::NewProject { .. } => "Project creation",
        Wish::Time { .. } => "Time",
        Wish::Storage { .. } => "Storage",
        Wish::Pulses { .. } => "Pulse access",
        Wish::Membership { .. } => "Project access",
        Wish::Calibration { .. } => "Calibration access",
        Wish::Booking(_) => "Booking",
    };
    let subject = match request.wish.device() {
        Some(device) => describe(device, request.twin_of.is_some()),
        None => request.project_name.clone(),
    };
    format!("{kind} request for {subject}")
}

/// Writes the name of a device, and whether it is a digital twin, for texts without a badge.
fn describe(device: &str, is_twin: bool) -> String {
    let mark = if is_twin { " (digital twin)" } else { "" };
    format!("{device}{mark}")
}

/// Writes when a booking starts and ends, each on a line.
fn format_times(starts_at: DateTime<Utc>, ends_at: DateTime<Utc>) -> String {
    let format = "%-d %B %Y, %H:%M UTC";
    format!(
        "Start: {}\nEnd: {}\n",
        starts_at.format(format),
        ends_at.format(format)
    )
}

/// Writes a time in the largest unit of which there is at least one, as the pages do: "1.5 h".
fn format_seconds(seconds: f64) -> String {
    let (count, unit) = match seconds {
        ..=0.0 => (0.0, "h"),
        3600.0.. => (seconds / 3600.0, "h"),
        60.0.. => (seconds / 60.0, "min"),
        _ => (seconds, "s"),
    };
    format!("{} {unit}", (count * 10.0).round() / 10.0)
}
