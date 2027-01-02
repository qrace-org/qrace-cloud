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

use super::body::{Body, check_max_length};
use super::caller::{Admin, Caller, SignedIn, read_id};
use super::page::{Page, Part};
use super::requests::MAX_REASON;
use super::{Shared, finish};
use crate::error::{ApiError, ErrorBody};
use crate::services::accounts::{BookingWish, Decision, RequestStatus, User};
use crate::services::devices::{Asker, DeviceError, Request};

/// How many bookings are asked of a runner at once.
const PAGE_LENGTH: usize = 200;
/// How many bookings are asked of a runner at most, which could otherwise fill the memory with them.
const MAX_BOOKINGS: usize = 100_000;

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

/// What runs in a booking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskType {
    /// The jobs of those whom it is for, and those of others while they are idle.
    Ordinary,
    /// Calibrations by those whom it is for. Nothing of others runs in such a booking.
    Calibration,
}

/// Whether a booking stays.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BookingStatus {
    /// An administrator is to approve it. It keeps its time meanwhile, and goes if nobody has done so when it starts.
    Pending,
    #[default]
    Approved,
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
    task_types: Vec<TaskType>,
    status: BookingStatus,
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
    /// What is to run in it, at least one. For `calibration`, one needs leave to calibrate the device, and an administrator has to
    /// approve the booking.
    #[serde(default = "get_ordinary")]
    #[schema(min_items = 1)]
    task_types: Vec<TaskType>,
    /// Why, for the administrator who approves one for calibration.
    #[serde(default)]
    reason: String,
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
    /// Whether the laboratory lets users calibrate the device who have leave.
    is_calibration_allowed: bool,
}

/// Which bookings to list.
#[derive(Debug, Default, Deserialize, IntoParams)]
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
    /// One from before there were any others tells none.
    #[serde(default = "get_ordinary")]
    task_types: Vec<TaskType>,
    #[serde(default)]
    status: BookingStatus,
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
    /// One from before users could tells nothing.
    #[serde(default)]
    is_calibration_allowed: bool,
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
            task_types: booking.task_types,
            status: booking.status,
        }
    }
}

impl RunnerBooking {
    fn is_for_calibration(&self) -> bool {
        self.task_types.contains(&TaskType::Calibration)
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
///
/// One for calibration is pending, and a request for its approval goes to the administrators.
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
    check_task_types(&new.task_types)?;
    check_max_length("reason", &new.reason, MAX_REASON)?;
    let is_for_calibration = new.task_types.contains(&TaskType::Calibration);
    if is_for_calibration {
        shared
            .check_may_book_to_calibrate(&caller.user, &name)
            .await?;
    }
    let mut body = write_times(&times);
    if new.task_types != get_ordinary() {
        body["task_types"] = json!(new.task_types);
    }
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
    finish(async move {
        let booking = shared
            .ask_to_book(&name, &signed_in, request, is_for_calibration)
            .await?;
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
        if is_for_calibration {
            let reason = Some(new.reason.trim());
            shared
                .ask_for_approval(&name, &signed_in, &booking, reason)
                .await?;
        }
        shared.watchers.tell_of_booking(&name);
        let viewer = shared.find_booking_viewer(&signed_in).await?;
        Ok((StatusCode::CREATED, Json(viewer.show(booking))))
    })
    .await
}

/// Moves a booking of one's own that has not started to other times, or for an administrator, that of anyone. One that
/// cannot be moved there stays as it is. One for calibration has to be approved again.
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
    let old = shared
        .find_booking(&name, &signed_in, &id.to_string())
        .await?;
    let is_for_calibration = old.as_ref().is_some_and(RunnerBooking::is_for_calibration);
    shared.check_may_move(&name, &signed_in, old).await?;
    let request = Request::new("PUT", format!("/bookings/{id}")).with_json(&write_times(&times));
    finish(async move {
        let booking = shared
            .ask_to_book(&name, &signed_in, request, is_for_calibration)
            .await?;
        if booking.is_for_calibration() {
            shared
                .ask_for_approval(&name, &signed_in, &booking, None)
                .await?;
        }
        shared.watchers.tell_of_booking(&name);
        let viewer = shared.find_booking_viewer(&signed_in).await?;
        Ok(Json(viewer.show(booking)))
    })
    .await
}

/// Cancels a booking of one's own that has not started, or for an administrator, that of anyone, who is told. They cancel one for
/// calibration also while it is under way.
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
    let id = read_id(&id, "such booking")?.to_string();
    let signed_in = SignedIn::from(caller);
    let of_other = if signed_in.user.is_admin {
        let booking = shared.find_booking(&name, &signed_in, &id).await?;
        booking.filter(|booking| booking.user_id.as_ref() != Some(&signed_in.user.id))
    } else {
        None
    };
    finish(async move {
        shared.cancel(&name, &signed_in, &id).await?;
        for request_id in shared.requests.end_of_booking(&name, &id).await? {
            shared.notices.delete_of_request(&request_id).await?;
        }
        if let Some(booking) = of_other
            && let Some(user_id) = &booking.user_id
        {
            let (starts_at, ends_at) = (booking.start_utc, booking.end_utc);
            let told = shared.tell_of_cancelling(user_id, &name, starts_at, ends_at);
            Shared::log_untold(told.await);
        }
        shared.watchers.tell_of_booking(&name);
        Ok(StatusCode::NO_CONTENT)
    })
    .await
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
        is_calibration_allowed: rules.is_calibration_allowed,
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

    /// Refuses to move a booking that could not be made now: one for a project, without that project. An administrator may move one
    /// all the same, but none for calibration of a user without leave.
    async fn check_may_move(
        &self,
        device: &str,
        asker: &SignedIn,
        moved: Option<RunnerBooking>,
    ) -> Result<(), ApiError> {
        if let Some(booking) = &moved
            && booking.is_for_calibration()
        {
            if asker.user.is_admin {
                let user_id = booking.user_id.as_deref().unwrap_or_default();
                self.check_still_calibrates(user_id, device).await?;
            } else {
                self.check_may_book_to_calibrate(&asker.user, device)
                    .await?;
            }
        }
        if asker.user.is_admin {
            return Ok(());
        }
        match moved.and_then(|booking| booking.project_id) {
            Some(project_id) => {
                let user_id = &asker.user.id;
                self.projects.get_to_run(user_id, &project_id).await?;
                Ok(())
            }
            None => self.check_has_time(&asker.user).await,
        }
    }

    /// Refuses a user who may not calibrate a device, or who has asked for too much today to ask for an approval.
    async fn check_may_book_to_calibrate(&self, user: &User, device: &str) -> Result<(), ApiError> {
        if !self.calibrators.may_calibrate(&user.id, device).await? {
            return Err(ApiError::Forbidden(format!(
                "you have no leave to calibrate {device}: ask an administrator for it"
            )));
        }
        Ok(self.requests.check_may_ask(user).await?)
    }

    /// Refuses what an administrator lets a user do who may no longer calibrate a device.
    async fn check_still_calibrates(&self, user_id: &str, device: &str) -> Result<(), ApiError> {
        if !self.calibrators.may_calibrate(user_id, device).await? {
            let message = format!("the user may not calibrate {device}");
            return Err(ApiError::Conflict(message));
        }
        Ok(())
    }

    /// Has the runner of a device make or move a booking.
    async fn ask_to_book(
        &self,
        device: &str,
        asker: &SignedIn,
        request: Request,
        is_for_calibration: bool,
    ) -> Result<RunnerBooking, ApiError> {
        if !is_for_calibration {
            let answer = self.ask_device(device, asker, request).await?;
            return Ok(answer.read_json().await?);
        }
        let asker = Asker {
            is_calibrator: true,
            ..asker.to_asker()
        };
        let answer = self.links.ask(device, &asker, request).await?;
        answer.read_json().await.map_err(|error| match error {
            // It does not know what is signed.
            DeviceError::Refused { status: 401, .. } => ApiError::from(DeviceError::TooOld {
                device: device.to_owned(),
                action: "book it for calibration",
            }),
            DeviceError::Refused { status: 403, .. } => refuse_calibration(device),
            error => error.into(),
        })
    }

    /// Asks the administrators to approve a booking for calibration. If that fails, the booking is cancelled, as nobody would.
    async fn ask_for_approval(
        &self,
        device: &str,
        asker: &SignedIn,
        booking: &RunnerBooking,
        reason: Option<&str>,
    ) -> Result<(), ApiError> {
        let wish = BookingWish {
            device: device.to_owned(),
            booking_id: booking.id.clone(),
            project_id: booking.project_id.clone(),
            starts_at: booking.start_utc,
            ends_at: booking.end_utc,
        };
        let user_id = booking.user_id.as_ref().unwrap_or(&asker.user.id);
        // The notices of the request before it, if it was moved.
        let ended = self.requests.end_of_booking(device, &booking.id).await?;
        let asked = self.requests.create_for_booking(user_id, &wish, reason);
        let request = match asked.await {
            Ok(request) => request,
            Err(error) => {
                self.cancel(device, asker, &booking.id).await?;
                self.watchers.tell_of_booking(device);
                return Err(error.into());
            }
        };
        for request_id in ended {
            self.notices.delete_of_request(&request_id).await?;
        }
        Self::log_untold(self.tell_of_request(&request).await);
        Ok(())
    }

    /// Has the runner of a device approve or cancel a booking for calibration, if a user may decide so on a request and it is for
    /// that.
    pub(super) async fn decide_booking(
        &self,
        decider: &User,
        request_id: &str,
        decision: Decision<'_>,
    ) -> Result<(), ApiError> {
        let request = self.requests.get_to_decide(decider, request_id, decision);
        let request = request.await?;
        let Some(booking) = request.wish.booking() else {
            return Ok(());
        };
        let (device, id) = (&booking.device, &booking.booking_id);
        let order = if decision.is_granted {
            self.check_still_calibrates(&request.user_id, device)
                .await?;
            let times = BookingTimes {
                starts_at: booking.starts_at,
                ends_at: booking.ends_at,
            };
            // It approves no other times than those that were asked for.
            Request::new("POST", format!("/bookings/{id}/approve")).with_json(&write_times(&times))
        } else {
            Request::new("POST", format!("/bookings/{id}/decline"))
        };
        let asker = SignedIn::from(Admin(decider.clone()));
        let answer = self.ask_device(device, &asker, order).await?;
        match answer.read_success().await {
            Ok(_) => self.watchers.tell_of_booking(device),
            // Then there is nothing to cancel.
            Err(DeviceError::Refused { status: 404, .. }) if !decision.is_granted => {}
            Err(DeviceError::Refused { status: 404, .. }) => {
                let message = "the booking has started, or was moved or cancelled";
                return Err(ApiError::Conflict(message.to_owned()));
            }
            Err(DeviceError::Refused { status: 403, .. }) => {
                return Err(refuse_calibration(device));
            }
            Err(error) => return Err(error.into()),
        }
        Ok(())
    }

    /// Cancels the booking that a request of a user's own is for, if it is for one that nobody has decided on.
    pub(super) async fn withdraw_booking(
        &self,
        caller: &Caller,
        request_id: &str,
    ) -> Result<(), ApiError> {
        let request = self.requests.get_for(&caller.user, request_id).await?;
        let Some(booking) = request.wish.booking() else {
            return Ok(());
        };
        if request.user_id != caller.user.id || request.status != RequestStatus::Pending {
            return Ok(());
        }
        let asker = SignedIn::from(caller.clone());
        let cancelled = self.cancel(&booking.device, &asker, &booking.booking_id);
        match cancelled.await {
            Ok(()) => self.watchers.tell_of_booking(&booking.device),
            // It is gone already.
            Err(ApiError::Faulty(StatusCode::NOT_FOUND, _)) => {}
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /// Finds a booking that has not ended, of one's own or for an administrator, of anyone.
    async fn find_booking(
        &self,
        device: &str,
        asker: &SignedIn,
        id: &str,
    ) -> Result<Option<RunnerBooking>, ApiError> {
        let which = Which {
            since: Some(Utc::now()),
            until: None,
            mine: !asker.acts_as_admin(),
        };
        let bookings = self.fetch_bookings(device, asker, &which).await?;
        Ok(bookings.into_iter().find(|booking| booking.id == id))
    }

    /// Lists all bookings of one's own that the runner of a device has, past ones too.
    pub(super) async fn list_own_bookings(
        &self,
        device: &str,
        asker: &SignedIn,
    ) -> Result<Vec<Booking>, ApiError> {
        let viewer = self.find_booking_viewer(asker).await?;
        let own = Which {
            mine: true,
            ..Which::default()
        };
        let bookings = self.fetch_bookings(device, asker, &own).await?;
        let bookings = bookings.into_iter();
        Ok(bookings.map(|booking| viewer.show(booking)).collect())
    }

    /// Gets all such bookings from the runner of a device.
    async fn fetch_bookings(
        &self,
        device: &str,
        asker: &SignedIn,
        which: &Which,
    ) -> Result<Vec<RunnerBooking>, ApiError> {
        let mut bookings = Vec::new();
        for skip in (0..MAX_BOOKINGS).step_by(PAGE_LENGTH) {
            let (skip, limit) = (skip as i64, PAGE_LENGTH as i64);
            let query = write_query(which, Part { skip, limit }, asker);
            let request = Request::new("GET", format!("/bookings?{query}"));
            let answer = self.ask_device(device, asker, request).await?;
            let page: RunnerPage = answer.read_json().await?;
            let is_last = page.data.len() < PAGE_LENGTH;
            bookings.extend(page.data);
            if is_last {
                return Ok(bookings);
            }
        }
        let reason = format!("it has more than {MAX_BOOKINGS} such bookings");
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

/// Refuses a booking for nothing, or twice for the same.
fn check_task_types(task_types: &[TaskType]) -> Result<(), ApiError> {
    let count = |kind| task_types.iter().filter(|other| **other == kind).count();
    if task_types.is_empty() || task_types.iter().any(|kind| count(*kind) > 1) {
        let message = "task_types has ordinary, calibration or both";
        return Err(ApiError::Invalid(message.to_owned()));
    }
    Ok(())
}

/// The refusal of a runner whose laboratory lets nobody calibrate.
fn refuse_calibration(device: &str) -> ApiError {
    ApiError::Forbidden(format!(
        "the laboratory of {device} does not let users calibrate it"
    ))
}

/// What runs in a booking that does not say it.
fn get_ordinary() -> Vec<TaskType> {
    vec![TaskType::Ordinary]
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
