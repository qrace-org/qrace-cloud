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
//! How the cloud forgets: users who want it or come no more, and what is too old.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};

use super::Shared;
use crate::error::ApiError;
use crate::libs::db;
use crate::libs::db::time::to_millis;
use crate::services::accounts::{Cancellation, User};
use crate::services::devices::{Asker, DeviceError, Request};
use crate::services::notices::{NewNotice, NoticeKind, Severity};

/// Who did it, in the audit, when nobody asked for it.
const CLOUD: &str = "cloud";
/// How long the changes to files are kept for those who write in them at once.
const MAX_CHANGE_AGE: TimeDelta = TimeDelta::days(1);
/// How long it is kept which changes of a page were taken, for one that is offline meanwhile.
const MAX_CLIENT_AGE: TimeDelta = TimeDelta::days(30);

impl Shared {
    /// Forgets a user here, and has their devices do so as soon as each is online. With `unused_since`, one who has been here
    /// after that time is not found.
    pub async fn erase(
        self: &Arc<Self>,
        user_id: &str,
        actor: &str,
        unused_since: Option<DateTime<Utc>>,
    ) -> Result<(), ApiError> {
        let devices = self.devices.list_names().await?;
        self.erasures.begin(user_id, &devices, unused_since).await?;
        self.note_of(actor, "erase-user", user_id).await?;
        let projects = self.projects.list(Some(user_id), 0, i64::MAX).await?;
        self.finish_erasure(user_id).await?;
        self.empty_closed_jobs().await;
        for project in projects {
            Self::log_untold(self.tell_members(&project.id).await);
        }
        self.forget_soon();
        Ok(())
    }

    /// Has each device that is online do at once what it has yet to forget and to cancel.
    pub(super) fn forget_soon(self: &Arc<Self>) {
        // In a task of its own, as a device may take its time.
        let shared = self.clone();
        tokio::spawn(async move { shared.forget_at_devices().await });
    }

    /// Goes on with what could not be forgotten at once, and forgets what has become too old.
    pub async fn forget_old(self: &Arc<Self>) -> Result<(), ApiError> {
        for user_id in self.erasures.list_begun().await? {
            if let Err(error) = self.finish_erasure(&user_id).await {
                tracing::error!("the user {user_id} is not forgotten yet: {error}");
            }
        }
        self.leave_deleted_devices().await?;
        self.empty_closed_jobs().await;
        self.forget_at_devices().await;
        self.forget_unused_accounts().await?;
        let retention = &self.config.retention;
        if let Some(before) = find_start(retention.job_days) {
            for job_id in self.jobs.find_ended(before).await? {
                if let Err(error) = self.courier.forget(&job_id).await {
                    tracing::error!("the job {job_id} is not forgotten yet: {error}");
                }
            }
        }
        self.files
            .forget_changes(Utc::now() - MAX_CHANGE_AGE)
            .await?;
        self.files
            .forget_clients(Utc::now() - MAX_CLIENT_AGE)
            .await?;
        if let Some(before) = find_start(retention.request_days) {
            self.requests.delete_ended(before).await?;
        }
        if let Some(before) = find_start(retention.notice_days) {
            self.notices.delete_old(before).await?;
        }
        if let Some(before) = find_start(retention.audit_days) {
            sqlx::query("DELETE FROM audit WHERE happened_at < $1")
                .bind(to_millis(before))
                .execute(self.db.pool())
                .await
                .map_err(db::DbError::from)?;
        }
        Ok(())
    }

    /// Waits for nothing more of devices that were deleted: their open jobs fail, and they are not told whom to forget.
    pub(super) async fn leave_deleted_devices(&self) -> Result<(), ApiError> {
        self.jobs.leave_deleted_devices().await?;
        self.clear_copies.leave_deleted_devices().await?;
        Ok(self.erasures.leave_deleted_devices().await?)
    }

    /// Drops what is in the encrypted jobs of projects that are gone, and the keys with it. What fails is tried again in time.
    pub(super) async fn empty_closed_jobs(&self) {
        if let Err(error) = self.courier.empty_closed().await {
            tracing::error!("the jobs of a deleted project still have their contents: {error}");
        }
    }

    /// Deletes the jobs of a user, and then the user.
    async fn finish_erasure(&self, user_id: &str) -> Result<(), ApiError> {
        for job_id in self.jobs.find_of_user(user_id).await? {
            self.courier.forget(&job_id).await?;
        }
        Ok(self.erasures.finish(user_id).await?)
    }

    /// Has each device that is online forget the users that it has not forgotten yet, and cancel the bookings that are to go.
    async fn forget_at_devices(&self) {
        let _turn = self.forgetting.lock().await;
        let devices = match self.devices.list_names().await {
            Ok(devices) => devices,
            Err(error) => {
                tracing::error!("the devices are not told whom to forget: {error}");
                return;
            }
        };
        for device in devices {
            if self.links.is_open(&device)
                && let Err(error) = self.forget_at_device(&device).await
            {
                tracing::warn!("{device} has yet to forget users or to cancel bookings: {error}");
            }
        }
    }

    /// Has a device forget the users that it has not forgotten yet, whose jobs and bookings it cancels, and cancel the bookings that
    /// are to go.
    async fn forget_at_device(&self, device: &str) -> Result<(), ApiError> {
        for user_id in self.erasures.list_at_device(device).await? {
            // One that it does not know is forgotten.
            if self
                .delete_at(device, format!("/users/{user_id}"), true)
                .await?
            {
                self.erasures.note_forgotten(device, &user_id).await?;
                self.watchers.tell_of_booking(device);
            }
        }
        for what in self.calibrators.list_cancellations(device).await? {
            let path = match &what {
                Cancellation::Calibration(user_id) => format!("/users/{user_id}/calibration"),
                Cancellation::Project(id) => format!("/projects/{id}/bookings"),
            };
            // A runner that does not know the path has cancelled nothing, and does so once it is a newer one.
            if self.delete_at(device, path, false).await? {
                self.calibrators.note_cancelled(device, &what).await?;
                self.watchers.tell_of_booking(device);
            }
        }
        Ok(())
    }

    /// Has a device delete what is at a path, and says whether that is gone. If the device finds nothing there, `is_gone_if_missing` says it.
    /// A device that refuses may delete something else all the same.
    async fn delete_at(
        &self,
        device: &str,
        path: String,
        is_gone_if_missing: bool,
    ) -> Result<bool, ApiError> {
        let asker = Asker {
            is_admin: true,
            ..Asker::default()
        };
        let request = Request::new("DELETE", path.clone());
        let answer = self.links.ask(device, &asker, request).await?;
        match answer.read_success().await {
            Ok(_) => Ok(true),
            Err(DeviceError::Refused { status: 404, .. }) if is_gone_if_missing => Ok(true),
            Err(error @ DeviceError::Refused { .. }) => {
                tracing::warn!("{device} has not deleted {path} yet: {error}");
                Ok(false)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Forgets the users who have not been here for long, once they were told by mail and did not come.
    async fn forget_unused_accounts(self: &Arc<Self>) -> Result<(), ApiError> {
        let retention = &self.config.retention;
        let Some(max_age) = retention.unused_account_days.map(to_days) else {
            return Ok(());
        };
        let notice = to_days(retention.warning_days);
        let now = Utc::now();
        for user in self.erasures.find_unused(now - (max_age - notice)).await? {
            let warning = self
                .notices
                .find_last(&user.id, NoticeKind::Account, user.last_active_at)
                .await?;
            let done = match warning {
                Some((warning, _)) if warning.ends_at.is_some_and(|ends_at| ends_at > now) => {
                    Ok(())
                }
                Some((_, true)) => self.erase_unused(&user).await,
                // The mail did not go out, so they do not know.
                Some((_, false)) | None => self.warn_of_erasure(&user, now + notice).await,
            };
            if let Err(error) = done {
                tracing::error!("the unused account {} is there yet: {error}", user.id);
            }
        }
        Ok(())
    }

    /// Forgets a user who did not come, unless they have just done so.
    async fn erase_unused(self: &Arc<Self>, user: &User) -> Result<(), ApiError> {
        let unused_since = Some(user.last_active_at);
        match self.erase(&user.id, CLOUD, unused_since).await {
            Err(ApiError::NotFound(_)) => Ok(()),
            // They own a project that others may need.
            Err(ApiError::Conflict(reason)) => {
                tracing::info!("the unused account {} stays: {reason}", user.id);
                Ok(())
            }
            done => done,
        }
    }

    /// Tells a user that they will be forgotten unless they come. The notice ends when that is due.
    async fn warn_of_erasure(&self, user: &User, at: DateTime<Utc>) -> Result<(), ApiError> {
        let title = format!("Your account will be deleted on {}", at.format("%-d %B %Y"));
        let mut body = "You have not been here for long. Sign in before then to keep your account. If you do not, it is deleted \
                        with your jobs and what they measured."
            .to_owned();
        let lost = self.list_lost_to_others(&user.id).await?;
        if !lost.is_empty() {
            let names: Vec<_> = lost.iter().map(|lost| format!("“{}”", lost.name)).collect();
            let names = names.join(", ");
            body += &format!(
                " Nobody else can open {names}: confirm another member there, or its members lose what is in there."
            );
        }
        let notice = NewNotice {
            ends_at: Some(at),
            ..NewNotice::new(NoticeKind::Account, Severity::Warning, &title, &body)
        };
        self.notices.tell(&user.id, &notice).await?;
        Ok(())
    }
}

/// The time before which something is too old, if anything ever is.
fn find_start(max_days: Option<u32>) -> Option<DateTime<Utc>> {
    max_days.map(|days| Utc::now() - to_days(days))
}

fn to_days(days: u32) -> TimeDelta {
    TimeDelta::days(days.into())
}
