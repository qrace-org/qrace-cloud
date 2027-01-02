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
//! What a cloud holds about people, and how they get and delete it.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use futures_util::future::join_all;
use serde::Serialize;
use sqlx::Row;
use utoipa::ToSchema;

use super::Shared;
use super::bookings::Booking;
use super::caller::{Admin, Browser, Caller, SignedIn};
use super::files::OpenFile;
use super::jobs::Job;
use super::notices::{Notice, NoticeKind};
use super::projects::Project;
use super::requests::Request;
use super::tokens::Token;
use super::users::User;
use super::versions::OpenFileVersion;
use crate::config::{LegalBasis, Retention};
use crate::error::{ApiError, ErrorBody};
use crate::libs::db::DbError;
use crate::libs::db::time::from_millis;
use crate::services::accounts::{self, RequestFilter};
use crate::services::devices::{Device, Properties};
use crate::services::files;
use crate::services::jobs::{Data, JobFilter};

/// Who is responsible for what the cloud holds about people, and how long it holds it.
#[derive(Debug, Serialize, ToSchema)]
pub struct PrivacyInfo {
    /// Who runs the cloud.
    #[serde(skip_serializing_if = "Option::is_none")]
    controller: Option<String>,
    /// Whom to ask about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    contact: Option<String>,
    /// Where a policy of their own for the cloud is, instead of one made of what is here.
    #[serde(skip_serializing_if = "Option::is_none")]
    policy_url: Option<String>,
    legal_basis: LegalBasis,
    /// Who else gets any of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    recipients: Option<String>,
    /// Where it goes outside the EU and the EEA.
    #[serde(skip_serializing_if = "Option::is_none")]
    transfers: Option<String>,
    /// Whom to complain to.
    #[serde(skip_serializing_if = "Option::is_none")]
    authority: Option<String>,
    /// How many days the log is kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    log_days: Option<u32>,
    retention: Retention,
    /// How long the runners of the devices keep things of their own.
    device_retention: DeviceRetention,
}

/// How many days the runners of the devices keep things of their own: the longest of them. It is left out unless each tells.
#[derive(Debug, Serialize, ToSchema)]
pub struct DeviceRetention {
    /// A job that has ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    job_days: Option<i64>,
    /// A booking after its end.
    #[serde(skip_serializing_if = "Option::is_none")]
    past_booking_days: Option<i64>,
}

/// All that a cloud holds about a user. The circuits of each job and what it measured are at the addresses given with it.
#[derive(Debug, Serialize, ToSchema)]
pub struct PersonalData {
    user: User,
    logins: Vec<Login>,
    /// When each of the browsers that they are signed in with will be signed out.
    sessions_end_at: Vec<DateTime<Utc>>,
    /// When they last chose their passphrase, if they have one. The cloud has neither that nor the keys it opens in the clear.
    passphrase_set_at: Option<DateTime<Utc>>,
    /// Those that they are a member of.
    projects: Vec<Project>,
    /// Those of their own project, and those that they changed last in others that they are in.
    files: Vec<ProjectFile>,
    /// The versions of files that they made, in any project that they are in.
    file_versions: Vec<OpenFileVersion>,
    /// Their encrypted projects that do not open here, so that their files are missing.
    locked_projects: Vec<LockedProject>,
    tokens: Vec<Token>,
    jobs: Vec<Job>,
    /// Those that are over too, as long as the runner of the device keeps them.
    bookings: Vec<DeviceBookings>,
    /// The devices that did not answer, so that their bookings are missing here.
    missing_devices: Vec<String>,
    requests: Vec<Request>,
    notices: Vec<Notice>,
    /// The kinds of notices that they want no mail of.
    refused_mail: Vec<NoticeKind>,
    /// What they have changed for others or in projects.
    changes: Vec<Change>,
}

/// What a user wrote in the projects that they are in.
struct OwnFiles {
    projects: Vec<accounts::Project>,
    files: Vec<files::OpenFile>,
    versions: Vec<files::OpenVersion>,
    locked_projects: Vec<LockedProject>,
}

/// An encrypted project whose files are missing in what one gets about oneself.
#[derive(Debug, Serialize, ToSchema)]
pub struct LockedProject {
    project_id: String,
    /// Why it does not open, and what one can do about it.
    reason: String,
}

/// A file, and the project that it is in.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectFile {
    project_id: String,
    #[serde(flatten)]
    file: OpenFile,
}

/// The bookings of a device.
#[derive(Debug, Serialize, ToSchema)]
pub struct DeviceBookings {
    device: String,
    bookings: Vec<Booking>,
}

/// How a user signs in.
#[derive(Debug, Serialize, ToSchema)]
pub struct Login {
    provider: String,
    /// Who they are for the provider.
    subject: String,
    /// The email that this login last gave them.
    email: String,
}

/// Something that a user changed.
#[derive(Debug, Serialize, ToSchema)]
pub struct Change {
    happened_at: DateTime<Utc>,
    action: String,
    /// What it was done to.
    subject: String,
}

impl From<files::OpenFile> for ProjectFile {
    fn from(open: files::OpenFile) -> Self {
        Self {
            project_id: open.file.project_id.clone(),
            file: open.into(),
        }
    }
}

/// Says who is responsible for what the cloud holds about people, and how long it holds it.
#[utoipa::path(
    get,
    path = "/privacy",
    tag = "privacy",
    responses((status = 200, body = PrivacyInfo))
)]
pub async fn get_privacy(State(shared): State<Arc<Shared>>) -> Result<Json<PrivacyInfo>, ApiError> {
    let privacy = shared.config.privacy.clone();
    let devices = shared.devices.list(|_| false).await?;
    Ok(Json(PrivacyInfo {
        controller: privacy.controller,
        contact: privacy.contact,
        policy_url: privacy.policy_url.map(String::from),
        legal_basis: privacy.legal_basis,
        recipients: privacy.recipients,
        transfers: privacy.transfers,
        authority: privacy.authority,
        log_days: privacy.log_days,
        retention: shared.config.retention.clone(),
        device_retention: DeviceRetention {
            job_days: find_longest(&devices, |properties| properties.job_days),
            past_booking_days: find_longest(&devices, |properties| properties.past_booking_days),
        },
    }))
}

/// Gets all that the cloud holds about oneself, and one's bookings, which the devices are asked for. It names those that did not
/// answer.
#[utoipa::path(
    get,
    path = "/me/data",
    tag = "privacy",
    responses((status = 200, body = PersonalData), (status = 401, body = ErrorBody))
)]
pub async fn get_my_data(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
) -> Result<Json<PersonalData>, ApiError> {
    const ALL: i64 = i64::MAX;
    let own = shared.collect_files(&caller).await?;
    let signed_in = SignedIn::from(caller);
    let (bookings, missing_devices) = shared.collect_bookings(&signed_in).await?;
    let user = signed_in.user;
    let id = user.id.as_str();
    let logins = shared.users.list_logins(id).await?.into_iter();
    let own_jobs = JobFilter {
        user_id: Some(id),
        ..JobFilter::default()
    };
    let mut jobs = shared.jobs.list(&own_jobs, 0, ALL).await?;
    // Of these there is no file any more, only the result, which a list leaves out.
    for job in jobs.iter_mut().filter(|job| job.data == Data::Missing) {
        *job = shared.jobs.get(&job.id).await?;
    }
    let made = RequestFilter {
        is_to_decide: false,
        status: None,
    };
    let data = PersonalData {
        logins: logins
            .map(|login| Login {
                provider: login.provider,
                subject: login.subject,
                email: login.email,
            })
            .collect(),
        sessions_end_at: shared.sessions.list_ends(id).await?,
        passphrase_set_at: shared.keys.find_set_time(id).await?,
        projects: convert(own.projects),
        files: convert(own.files),
        file_versions: convert(own.versions),
        locked_projects: own.locked_projects,
        tokens: convert(shared.tokens.list(&user, 0, ALL).await?),
        jobs: jobs.into_iter().map(|job| shared.show(job)).collect(),
        bookings,
        missing_devices,
        requests: convert(shared.requests.list(&user, made, 0, ALL).await?),
        notices: convert(shared.notices.list(id, false, 0, ALL).await?),
        refused_mail: convert(shared.notices.get_mail_refusals(id).await?),
        changes: shared.list_changes(id).await?,
        user: user.into(),
    };
    Ok(Json(data))
}

/// Deletes oneself, with one's jobs and what they measured, for good. In a browser only.
///
/// One's bookings go too, and jobs that run are cancelled, as soon as each device is online. Who owns a project that is not
/// only theirs gives it to another member first, or deletes it.
#[utoipa::path(
    delete,
    path = "/me",
    tag = "privacy",
    responses(
        (status = 204, description = "Deleted"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn delete_me(
    State(shared): State<Arc<Shared>>,
    Browser(user): Browser,
) -> Result<StatusCode, ApiError> {
    shared.erase(&user.id, &user.id, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes a user, as they would themselves. For administrators.
#[utoipa::path(
    delete,
    path = "/users/{id}",
    tag = "privacy",
    params(("id" = String, Path)),
    responses(
        (status = 204, description = "Deleted"),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn delete_user(
    State(shared): State<Arc<Shared>>,
    Admin(admin): Admin,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    shared.erase(&id, &admin.id, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

impl Shared {
    /// Collects what a user wrote in the projects that they are in, as far as they can open it here.
    async fn collect_files(&self, caller: &Caller) -> Result<OwnFiles, ApiError> {
        let id = &caller.user.id;
        let mut own = OwnFiles {
            projects: self.projects.list(Some(id), 0, i64::MAX).await?,
            files: Vec::new(),
            versions: Vec::new(),
            locked_projects: Vec::new(),
        };
        for project in &own.projects {
            let reason = match self.collect_files_of(caller, &project.id).await {
                Ok((files, versions)) => {
                    own.files.extend(files);
                    own.versions.extend(versions);
                    continue;
                }
                Err(ApiError::Locked(reason)) => reason.to_owned(),
                // All else that is theirs is not to be missing for it.
                Err(ApiError::Broken(what)) => {
                    tracing::error!(
                        "{what} cannot be decrypted, and is missing in the data of {id}"
                    );
                    "it cannot be decrypted: ask an administrator to read the log".to_owned()
                }
                Err(error) => return Err(error),
            };
            own.locked_projects.push(LockedProject {
                project_id: project.id.clone(),
                reason,
            });
        }
        own.files
            .sort_by(|one, other| one.file.path.cmp(&other.file.path));
        own.versions.sort_by_key(|open| open.version.created_at);
        Ok(own)
    }

    /// Collects what a user wrote in one project, or nothing of it if some does not open.
    async fn collect_files_of(
        &self,
        caller: &Caller,
        project_id: &str,
    ) -> Result<(Vec<files::OpenFile>, Vec<files::OpenVersion>), ApiError> {
        let open = self.open_project(caller, project_id).await?;
        let id = &caller.user.id;
        Ok((
            self.files.list_of_user(&open, id).await?,
            self.files.list_versions_of_user(&open, id).await?,
        ))
    }

    /// Gets the bookings of a user from each device, and the names of those that did not answer.
    async fn collect_bookings(
        &self,
        user: &SignedIn,
    ) -> Result<(Vec<DeviceBookings>, Vec<String>), ApiError> {
        let devices = self.devices.list(|_| false).await?;
        let answers = join_all(devices.into_iter().map(async |device| {
            let bookings = self.list_own_bookings(&device.properties.name, user).await;
            (device.properties.name, bookings)
        }));
        let (mut found, mut missing) = (Vec::new(), Vec::new());
        for (device, bookings) in answers.await {
            match bookings {
                Ok(bookings) => found.push(DeviceBookings { device, bookings }),
                Err(_) => missing.push(device),
            }
        }
        Ok((found, missing))
    }

    /// Lists what a user has changed, the newest first.
    async fn list_changes(&self, user_id: &str) -> Result<Vec<Change>, DbError> {
        let rows = sqlx::query(
            "SELECT happened_at, action, subject FROM audit WHERE actor = $1 ORDER BY happened_at DESC, id",
        )
        .bind(user_id)
        .fetch_all(self.db.pool())
        .await?;
        let read = |row: &sqlx::any::AnyRow| {
            Ok(Change {
                happened_at: from_millis(row.try_get("happened_at")?),
                action: row.try_get("action")?,
                subject: row.try_get("subject")?,
            })
        };
        Ok(rows.iter().map(read).collect::<Result<_, sqlx::Error>>()?)
    }
}

/// The most days that a device tells, if each of them does.
fn find_longest(devices: &[Device], read: impl Fn(&Properties) -> Option<i64>) -> Option<i64> {
    let days = devices.iter().map(|device| read(&device.properties));
    days.collect::<Option<Vec<_>>>()?.into_iter().max()
}

/// Gives things as the API shows them.
fn convert<From, To: std::convert::From<From>>(things: Vec<From>) -> Vec<To> {
    things.into_iter().map(To::from).collect()
}
