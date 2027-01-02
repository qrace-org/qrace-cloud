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

//! Bookings: times in which a device runs the jobs of one user or one project. Its runner keeps them, and its rules hold.

use std::collections::HashSet;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::form_urlencoded::Serializer;
use utoipa::{IntoParams, ToSchema};

use super::Shared;
use super::body::Body;
use super::caller::{Caller, SignedIn, read_id};
use super::page::{Page, Part};
use crate::error::{ApiError, ErrorBody};
use crate::services::accounts::User;
use crate::services::devices::{DeviceError, Request};

/// How many bookings are asked of a runner at once.
const PAGE_LENGTH: usize = 200;
/// How many bookings are asked of a runner at most, which could otherwise fill the memory with them.
const MAX_OWN_BOOKINGS: usize = 100_000;

/// Whose jobs go first in a booking.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BookingScope {
    /// Those of who booked it.
    #[default]
    Individual,
    /// Those that any member runs for the project, the oldest first.
    Project,
}

/// A time in which a device runs the jobs of one user or one project.
#[derive(Debug, Serialize, ToSchema)]
pub struct Booking {
    id: String,
    /// Whose it is. Only they and administrators are told.
    #[serde(skip_serializing_if = "Option::is_none")]
    user_id: Option<String>,
    scope: BookingScope,
    /// The project that it is for. Only its members and administrators are told.
    #[serde(skip_serializing_if = "Option::is_none")]
    project_id: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
}

/// When a device is to be booked, and for whom.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewBooking {
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    #[serde(default)]
    scope: BookingScope,
    /// The project that it is for, with the scope `project`.
    project_id: Option<String>,
}

/// The times that a booking is moved to.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BookingTimes {
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
}

/// What a device allows in a booking.
#[derive(Debug, Serialize, ToSchema)]
pub struct BookingRules {
    /// In seconds.
    min_length: f64,
    /// In seconds.
    max_length: f64,
    /// The bookings of one user that may start on a day, in UTC.
    max_per_day: u64,
    /// How long, in seconds, the user may run nothing before the device runs jobs of others meanwhile.
    max_idle_time: u64,
    /// How far ahead a booking may start, in days.
    max_days_ahead: u32,
}

/// Which bookings to list.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Which {
    /// Those that end then or later, so one that is running then is there too.
    since: Option<DateTime<Utc>>,
    /// Those that start then or earlier.
    until: Option<DateTime<Utc>>,
    /// Only one's own.
    #[serde(default)]
    mine: bool,
}

/// A booking, as a runner writes it.
#[derive(Debug, Deserialize)]
struct RunnerBooking {
    id: String,
    user_id: Option<String>,
    project_id: Option<String>,
    start_utc: DateTime<Utc>,
    end_utc: DateTime<Utc>,
}

/// The bookings of a device, as its runner lists them.
#[derive(Debug, Deserialize)]
struct RunnerPage {
    data: Vec<RunnerBooking>,
}

/// What a runner says of how its device is booked.
#[derive(Debug, Deserialize)]
struct RunnerRules {
    min_time_slot_length: f64,
    max_time_slot_length: f64,
    max_slots_per_day: u64,
    max_idle_time: u64,
}

/// One who asks for bookings, and sees of each what they may.
struct BookingViewer<'a> {
    asker: &'a SignedIn,
    /// Those that they are a member of.
    project_ids: HashSet<String>,
}

impl BookingViewer<'_> {
    /// The booking, as they may see it.
    fn show(&self, booking: RunnerBooking) -> Booking {
        let is_admin = self.asker.acts_as_admin();
        let is_own = |id: &String| is_admin || *id == self.asker.user.id;
        let is_of_project = |id: &String| is_admin || self.project_ids.contains(id);
        Booking {
            id: booking.id,
            user_id: booking.user_id.filter(is_own),
            scope: match booking.project_id {
                Some(_) => BookingScope::Project,
                None => BookingScope::Individual,
            },
            project_id: booking.project_id.filter(is_of_project),
            starts_at: booking.start_utc,
            ends_at: booking.end_utc,
        }
    }
}

/// Lists the bookings of a device, by when they start.
#[utoipa::path(
    get,
    path = "/devices/{name}/bookings",
    tag = "bookings",
    params(("name" = String, Path), Which, Part),
    responses(
        (status = 200, body = Page<Booking>),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn list_bookings(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Path(name): Path<String>,
    Query(which): Query<Which>,
    part: Part,
) -> Result<Json<Page<Booking>>, ApiError> {
    let query = write_query(&which, part, &signed_in);
    let request = Request::new("GET", format!("/bookings?{query}"));
    let answer = shared.ask_device(&name, &signed_in, request).await?;
    let page: RunnerPage = answer.read_json().await?;
    let viewer = shared.find_booking_viewer(&signed_in).await?;
    let bookings = page.data.into_iter();
    let data = bookings.map(|booking| viewer.show(booking)).collect();
    Ok(Json(part.hold::<Booking, Booking>(data)))
}

/// Books a device for oneself, or for a project that one is a member of. It needs a project that may run jobs.
#[utoipa::path(
    post,
    path = "/devices/{name}/bookings",
    tag = "bookings",
    params(("name" = String, Path)),
    request_body = NewBooking,
    responses(
        (status = 201, body = Booking),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "Another booking is in the way"),
        (status = 422, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn create_booking(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path(name): Path<String>,
    Body(new): Body<NewBooking>,
) -> Result<(StatusCode, Json<Booking>), ApiError> {
    let times = BookingTimes {
        starts_at: new.starts_at,
        ends_at: new.ends_at,
    };
    check_times(&times, shared.config.limits.max_booking_days)?;
    let mut body = write_times(&times);
    match (new.scope, new.project_id) {
        (BookingScope::Individual, None) => shared.check_has_time(&caller.user).await?,
        (BookingScope::Project, Some(id)) => {
            let project = shared.projects.get_to_run(&caller.user.id, &id).await?;
            body["scope"] = json!(BookingScope::Project);
            body["project_id"] = json!(project.id);
        }
        (BookingScope::Individual, Some(_)) | (BookingScope::Project, None) => {
            let message = "a booking has a project_id if its scope is project, and only then";
            return Err(ApiError::Invalid(message.to_owned()));
        }
    }
    let signed_in = SignedIn::from(caller);
    let request = Request::new("POST", "/bookings").with_json(&body);
    let answer = shared.ask_device(&name, &signed_in, request).await?;
    let booking: RunnerBooking = answer.read_json().await?;
    if new.scope == BookingScope::Project && booking.project_id.is_none() {
        // A runner from before there were such bookings has booked for the user alone.
        let cancelled = shared.cancel(&name, &signed_in, &booking.id).await;
        shared.watchers.tell_of_booking(&name);
        return Err(ApiError::from(DeviceError::TooOld {
            device: name,
            action: match cancelled {
                Ok(()) => "book it for a project",
                Err(_) => "book it for a project, and has booked it for you alone",
            },
        }));
    }
    shared.watchers.tell_of_booking(&name);
    let viewer = shared.find_booking_viewer(&signed_in).await?;
    Ok((StatusCode::CREATED, Json(viewer.show(booking))))
}

/// Moves a booking of one's own that has not started to other times, or for an administrator, that of anyone. One that
/// cannot be moved there stays as it is.
#[utoipa::path(
    put,
    path = "/devices/{name}/bookings/{id}",
    tag = "bookings",
    params(("name" = String, Path), ("id" = String, Path)),
    request_body = BookingTimes,
    responses(
        (status = 200, body = Booking),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "Another booking is in the way"),
        (status = 422, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn change_booking(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((name, id)): Path<(String, String)>,
    Body(times): Body<BookingTimes>,
) -> Result<Json<Booking>, ApiError> {
    let id = read_id(&id, "such booking")?;
    check_times(&times, shared.config.limits.max_booking_days)?;
    let signed_in = SignedIn::from(caller);
    if !signed_in.user.is_admin {
        shared
            .check_may_move(&name, &signed_in, &id.to_string())
            .await?;
    }
    let request = Request::new("PUT", format!("/bookings/{id}")).with_json(&write_times(&times));
    let answer = shared.ask_device(&name, &signed_in, request).await?;
    let booking: RunnerBooking = answer.read_json().await?;
    shared.watchers.tell_of_booking(&name);
    let viewer = shared.find_booking_viewer(&signed_in).await?;
    Ok(Json(viewer.show(booking)))
}

/// Cancels a booking of one's own that has not started, or for an administrator, of anyone.
#[utoipa::path(
    delete,
    path = "/devices/{name}/bookings/{id}",
    tag = "bookings",
    params(("name" = String, Path), ("id" = String, Path)),
    responses(
        (status = 204, description = "Cancelled"),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn cancel_booking(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Path((name, id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let id = read_id(&id, "such booking")?;
    shared
        .cancel(&name, &caller.into(), &id.to_string())
        .await?;
    shared.watchers.tell_of_booking(&name);
    Ok(StatusCode::NO_CONTENT)
}

/// Gets what a device allows in a booking.
#[utoipa::path(
    get,
    path = "/devices/{name}/booking-rules",
    tag = "bookings",
    params(("name" = String, Path)),
    responses(
        (status = 200, body = BookingRules),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn get_booking_rules(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Path(name): Path<String>,
) -> Result<Json<BookingRules>, ApiError> {
    let request = Request::new("GET", "/bookings/config");
    let answer = shared.ask_device(&name, &signed_in, request).await?;
    let rules: RunnerRules = answer.read_json().await?;
    Ok(Json(BookingRules {
        min_length: rules.min_time_slot_length,
        max_length: rules.max_time_slot_length,
        max_per_day: rules.max_slots_per_day,
        max_idle_time: rules.max_idle_time,
        max_days_ahead: shared.config.limits.max_booking_days,
    }))
}

impl Shared {
    /// Finds what one who asks may see of bookings.
    async fn find_booking_viewer<'a>(
        &self,
        asker: &'a SignedIn,
    ) -> Result<BookingViewer<'a>, ApiError> {
        let mut project_ids = self.projects.list_ids(&asker.user.id).await?;
        if let Some(id) = &asker.project_id {
            project_ids.retain(|own| own == id);
        }
        Ok(BookingViewer { asker, project_ids })
    }

    /// Has the runner of a device cancel a booking.
    async fn cancel(&self, device: &str, asker: &SignedIn, id: &str) -> Result<(), ApiError> {
        let request = Request::new("POST", format!("/bookings/{id}/cancel"));
        let answer = self.ask_device(device, asker, request).await?;
        answer.read_success().await?;
        Ok(())
    }

    /// Refuses a user who could not make their booking now: one for a project, without that project.
    async fn check_may_move(
        &self,
        device: &str,
        asker: &SignedIn,
        id: &str,
    ) -> Result<(), ApiError> {
        let bookings = self.fetch_own_bookings(device, asker, Some(Utc::now()));
        let bookings = bookings.await?;
        let moved = bookings.into_iter().find(|booking| booking.id == id);
        match moved.and_then(|booking| booking.project_id) {
            Some(project_id) => {
                let user_id = &asker.user.id;
                self.projects.get_to_run(user_id, &project_id).await?;
                Ok(())
            }
            None => self.check_has_time(&asker.user).await,
        }
    }

    /// Lists all bookings of one's own that the runner of a device has, past ones too.
    pub(super) async fn list_own_bookings(
        &self,
        device: &str,
        asker: &SignedIn,
    ) -> Result<Vec<Booking>, ApiError> {
        let viewer = self.find_booking_viewer(asker).await?;
        let bookings = self.fetch_own_bookings(device, asker, None).await?;
        let bookings = bookings.into_iter();
        Ok(bookings.map(|booking| viewer.show(booking)).collect())
    }

    /// Gets the bookings of one's own from the runner of a device, or those that end at a time or later.
    async fn fetch_own_bookings(
        &self,
        device: &str,
        asker: &SignedIn,
        since: Option<DateTime<Utc>>,
    ) -> Result<Vec<RunnerBooking>, ApiError> {
        let own = Which {
            since,
            until: None,
            mine: true,
        };
        let mut bookings = Vec::new();
        for skip in (0..MAX_OWN_BOOKINGS).step_by(PAGE_LENGTH) {
            let (skip, limit) = (skip as i64, PAGE_LENGTH as i64);
            let query = write_query(&own, Part { skip, limit }, asker);
            let request = Request::new("GET", format!("/bookings?{query}"));
            let answer = self.ask_device(device, asker, request).await?;
            let page: RunnerPage = answer.read_json().await?;
            let is_last = page.data.len() < PAGE_LENGTH;
            bookings.extend(page.data);
            if is_last {
                return Ok(bookings);
            }
        }
        let reason = format!("it has more than {MAX_OWN_BOOKINGS} bookings of one user");
        Err(DeviceError::Unreadable(reason).into())
    }

    /// Refuses a user who may run nothing, or anyone who can sign in could keep a device from those who have time on it.
    async fn check_has_time(&self, user: &User) -> Result<(), ApiError> {
        if self.projects.has_time(user).await? {
            return Ok(());
        }
        let message = "none of your projects has time left on the devices";
        Err(ApiError::Forbidden(message.to_owned()))
    }
}

/// Refuses times that no device gives to a booking.
fn check_times(times: &BookingTimes, max_days: u32) -> Result<(), ApiError> {
    if times.ends_at <= times.starts_at {
        let message = "a booking ends after it starts";
        return Err(ApiError::Invalid(message.to_owned()));
    }
    if times.starts_at > Utc::now() + TimeDelta::days(max_days.into()) {
        let message = format!("a booking starts within {max_days} days");
        return Err(ApiError::Invalid(message));
    }
    Ok(())
}

/// The times of a booking as runners read them.
fn write_times(times: &BookingTimes) -> Value {
    json!({"start_utc": write_time(times.starts_at), "end_utc": write_time(times.ends_at)})
}

/// The query of a runner's bookings.
fn write_query(which: &Which, part: Part, asker: &SignedIn) -> String {
    let mut query = Serializer::new(String::new());
    query
        .append_pair("sort", "start_utc")
        .append_pair("skip", &part.skip.to_string())
        .append_pair("limit", &part.limit.to_string());
    for (field, time) in [("min_end_utc", which.since), ("max_start_utc", which.until)] {
        if let Some(time) = time {
            query.append_pair(field, &write_time(time));
        }
    }
    if which.mine {
        query.append_pair("user_id", &asker.user.id);
    }
    query.finish()
}

/// A time as runners read it.
fn write_time(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}
