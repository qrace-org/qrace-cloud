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

//! The bookings of the device

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::users::get_or_create_user;
use crate::http::device::Device;
use crate::http::middleware::auth::{
    check_calibration_allowed, check_may_calibrate, check_online, is_device_admin,
    verify_cloud_admin, verify_cloud_user,
};
use crate::http::reply::{ApiError, Reply, bad_request, model, not_found, success};
use crate::http::request::Request;
use crate::http::request::body::{self, Fields, Query};
use crate::http::router::{Route, routes};
use crate::libs::validation::json::Json;
use crate::libs::validation::values::{
    Coerced, Detail, Refusal, python_time, to_datetime, to_int, to_str,
};
use crate::services::access::users;
use crate::services::bookings;
use crate::services::bookings::{
    Booking, BookingColumn, BookingQuery, INDIVIDUAL_SCOPE, PROJECT_SCOPE, TaskType,
};

pub(super) const ROUTES: &[Route] = routes![
    POST "/bookings" => create_booking(device, request),
    PUT "/bookings/{booking_id}" => change_booking(device, request, booking_id),
    POST "/bookings/{booking_id}/cancel" => cancel_booking(device, request, booking_id),
    POST "/bookings/{booking_id}/approve" => approve_booking(device, request, booking_id),
    POST "/bookings/{booking_id}/decline" => decline_booking(device, request, booking_id),
    DELETE "/projects/{project_id}/bookings" => remove_project_bookings(device, request, project_id),
    GET "/bookings" => view_bookings(device, request),
    GET "/bookings/config" => view_limits(device, request),
];

/// The limits a booking must keep to
#[derive(Serialize)]
struct BookingsConfig {
    max_time_slot_length: f64,
    min_time_slot_length: f64,
    max_slots_per_day: i64,
    max_idle_time: i64,
    is_calibration_allowed: bool,
}

/// A page of the bookings asked for
#[derive(Serialize)]
struct Page {
    skip: i64,
    limit: Option<i64>,
    data: Vec<Booking>,
}

/// Books the device for the cloud's user or for their project, adding the user if new, and wakes
/// the heavy worker
async fn create_booking(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    let body = body::read(request)?;
    check_online(device).await?;
    let user_id = verify_cloud_user(device, request).await?;
    let mut fields = Fields::of(body)?;
    let project_id = read_project(&mut fields);
    let task_types = fields.given("task_types", to_task_types);
    let task_types = task_types.unwrap_or_else(|| vec![TaskType::Ordinary]);
    let times = read_booking_times(fields)?;
    if task_types.contains(&TaskType::Calibration) {
        check_may_calibrate(device, request)?;
    }
    get_or_create_user(device, &user_id).await?;
    let holder = (user_id, project_id);
    let booking = bookings::book(&device.db, &device.settings, holder, task_types, times).await?;
    device.wake_heavy_worker();
    model(&booking)
}

/// Moves a booking of the user's, or anyone's for an admin, to other times, and wakes the heavy
/// worker
async fn change_booking(
    device: &Device,
    request: &Request,
    booking_id: &str,
) -> Result<Reply, ApiError> {
    let body = body::read(request)?;
    check_online(device).await?;
    let user_id = verify_cloud_user(device, request).await?;
    let times = read_booking_times(Fields::of(body)?)?;
    let is_admin = check_is_admin(device, request, &user_id).await?;
    let db = &device.db;
    let old = bookings::find_own(db, device.name(), booking_id, &user_id, is_admin).await?;
    if old.is_for(TaskType::Calibration) {
        check_may_calibrate(device, request)?;
    }
    let booking = bookings::change(
        &device.db,
        &device.settings,
        booking_id,
        (&user_id, is_admin),
        times,
    )
    .await?;
    device.wake_heavy_worker();
    model(&booking)
}

/// Cancels a booking of the user's, or anyone's for an admin
async fn cancel_booking(
    device: &Device,
    request: &Request,
    booking_id: &str,
) -> Result<Reply, ApiError> {
    check_online(device).await?;
    let user_id = verify_cloud_user(device, request).await?;
    let is_admin = check_is_admin(device, request, &user_id).await?;
    bookings::cancel(&device.db, &device.settings, booking_id, &user_id, is_admin).await?;
    device.wake_heavy_worker();
    success(format!("Booking of id {booking_id} cancelled"))
}

/// Approves a booking for calibration at the times that the admin has seen, which the body names
async fn approve_booking(
    device: &Device,
    request: &Request,
    booking_id: &str,
) -> Result<Reply, ApiError> {
    let body = body::read(request)?;
    verify_cloud_admin(device, request).await?;
    check_calibration_allowed(device)?;
    let times = read_booking_times(Fields::of(body)?)?;
    bookings::approve(&device.db, &device.settings, booking_id, times).await?;
    success(format!("Booking of id {booking_id} approved"))
}

/// Deletes a booking for calibration that waits for approval, and wakes the heavy worker
async fn decline_booking(
    device: &Device,
    request: &Request,
    booking_id: &str,
) -> Result<Reply, ApiError> {
    verify_cloud_admin(device, request).await?;
    bookings::decline(&device.db, &device.settings, booking_id).await?;
    device.wake_heavy_worker();
    success(format!("Booking of id {booking_id} declined"))
}

/// Deletes the bookings for a project that have not ended, as the cloud has deleted it
async fn remove_project_bookings(
    device: &Device,
    request: &Request,
    project_id: &str,
) -> Result<Reply, ApiError> {
    verify_cloud_admin(device, request).await?;
    bookings::delete_of_project(&device.db, device.name(), project_id, Utc::now()).await?;
    device.wake_heavy_worker();
    success("Bookings deleted".to_owned())
}

/// A page of everyone's bookings of the device, filtered as the query asks
async fn view_bookings(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_cloud_user(device, request).await?;
    let filters = read_booking_query(request)?;
    let data = bookings::list(&device.db, device.name(), &filters).await?;
    let (skip, limit) = (filters.skip, filters.limit);
    model(&Page { skip, limit, data })
}

/// The device's limits on bookings
async fn view_limits(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_cloud_user(device, request).await?;
    let settings = &device.settings;
    model(&BookingsConfig {
        max_time_slot_length: settings.max_time_slot_length,
        min_time_slot_length: settings.min_time_slot_length,
        max_slots_per_day: settings.max_slots_per_day,
        max_idle_time: settings.max_idle_time,
        is_calibration_allowed: settings.is_cloud_calibration_allowed,
    })
}

/// The project that a booking is for, if its scope is one
fn read_project(fields: &mut Fields) -> Option<String> {
    if fields.given("scope", to_scope) == Some(PROJECT_SCOPE) {
        return fields.text("project_id");
    }
    let project_id = fields.value("project_id");
    if project_id != Json::Null {
        let message = "Input should be given with the scope 'project' only";
        let loc = ["body", "project_id"];
        let detail = Detail::new("value_error", &loc, message, project_id);
        fields.errors.push(detail);
    }
    None
}

/// The scope of a booking, which the body names
fn to_scope(value: &Json) -> Coerced<&'static str> {
    let scopes = [INDIVIDUAL_SCOPE, PROJECT_SCOPE];
    let scope = to_str(value)?;
    let found = scopes.into_iter().find(|name| *name == scope);
    found.ok_or_else(|| {
        let message = "Input should be 'individual' or 'project'";
        Refusal::new("literal_error", message)
    })
}

/// The types of task that a booking is for, at least one and each once
fn to_task_types(value: &Json) -> Coerced<Vec<TaskType>> {
    let message = "Input should be a list of 'ordinary' and 'calibration'";
    let refuse = || Refusal::new("literal_error", message);
    let Json::Array(names) = value else {
        return Err(refuse());
    };
    let mut task_types = Vec::new();
    for name in names {
        let kind = TaskType::from_name(&to_str(name)?).ok_or_else(refuse)?;
        if !task_types.contains(&kind) {
            task_types.push(kind);
        }
    }
    if task_types.is_empty() {
        return Err(refuse());
    }
    Ok(task_types)
}

/// The start and end that a booking is to have
fn read_booking_times(mut fields: Fields) -> Result<(DateTime<Utc>, DateTime<Utc>), ApiError> {
    let start = fields.required("start_utc", to_datetime);
    let end = fields.required("end_utc", to_datetime);
    let start = start.map(|time| time.to_utc());
    let end = end.map(|time| time.to_utc());
    if let (Some(start), Some(end)) = (start, end)
        && end < start
    {
        refuse_early_end(&mut fields, start, end);
    }
    match (start, end) {
        (Some(start), Some(end)) if fields.errors.is_empty() => Ok((start, end)),
        _ => Err(ApiError::Validation(fields.errors)),
    }
}

/// Whether the user may change and cancel others' bookings; an unknown user is refused, unless an admin
/// of the cloud
async fn check_is_admin(
    device: &Device,
    request: &Request,
    user_id: &str,
) -> Result<bool, ApiError> {
    let is_admin = is_device_admin(device, request);
    // the cloud knows its admins before they have used this device
    if !is_admin && users::get(&device.db, user_id).await?.is_none() {
        return Err(not_found(format!("the user of id {user_id} was not found")));
    }
    Ok(is_admin)
}

/// Which bookings the request's query asks for
fn read_booking_query(request: &Request) -> Result<BookingQuery, ApiError> {
    let mut query = Query::of(request);
    let skip = query.read("skip", to_int).unwrap_or(0);
    let limit = query.read("limit", to_int);
    let min_start_utc = query.read("min_start_utc", to_datetime);
    let max_start_utc = query.read("max_start_utc", to_datetime);
    let min_end_utc = query.read("min_end_utc", to_datetime);
    query.finish()?;
    Ok(BookingQuery {
        min_start_utc: min_start_utc.map(|time| time.to_utc()),
        max_start_utc: max_start_utc.map(|time| time.to_utc()),
        min_end_utc: min_end_utc.map(|time| time.to_utc()),
        user_id: request.query_value("user_id"),
        skip,
        limit,
        sort: parse_sort(&request.query_all("sort"))?,
    })
}

/// Adds pydantic's error of an end before the start to the body's errors
fn refuse_early_end(fields: &mut Fields, start: DateTime<Utc>, end: DateTime<Utc>) {
    let message = format!(
        "Value error, end_utc ({}) comes earlier than start_utc ({})",
        python_time(end),
        python_time(start)
    );
    let input = fields.value("end_utc");
    let context = Json::Object(Default::default());
    fields.errors.push(
        Detail::new("value_error", &["body", "end_utc"], message, input)
            .with_context("error", context),
    );
}

/// The columns to sort by, one written `-name` descending
fn parse_sort(fields: &[String]) -> Result<Vec<(BookingColumn, bool)>, ApiError> {
    fields
        .iter()
        .map(|field| {
            let is_descending = field.starts_with('-');
            let name = field.trim_start_matches('-');
            // the model has this name, but it is no column
            if name == "user" {
                return Err(ApiError::Internal("user is no column".to_owned()));
            }
            let column = BookingColumn::from_name(name)
                .ok_or_else(|| bad_request(format!("field {name} does not exist")))?;
            Ok((column, is_descending))
        })
        .collect()
}
