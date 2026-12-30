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
use qrace_runner_access::users;
use qrace_runner_bookings::{Booking, BookingColumn, BookingQuery};
use qrace_runner_validation::json::Json;
use qrace_runner_validation::values::{Detail, python_time, to_datetime, to_int};
use serde::Serialize;

use super::users::get_or_create_user;
use crate::http::device::Device;
use crate::http::middleware::auth::{check_online, is_cloud_admin, verify_cloud_user};
use crate::http::reply::{ApiError, Reply, bad_request, model, not_found, success};
use crate::http::request::Request;
use crate::http::request::body::{self, Fields, Query};
use crate::http::router::{Route, routes};

pub(super) const ROUTES: &[Route] = routes![
    POST "/bookings" => create_booking(device, request),
    PUT "/bookings/{booking_id}" => change_booking(device, request, booking_id),
    POST "/bookings/{booking_id}/cancel" => cancel_booking(device, request, booking_id),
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
}

/// A page of the bookings asked for
#[derive(Serialize)]
struct Page {
    skip: i64,
    limit: Option<i64>,
    data: Vec<Booking>,
}

/// Books the device for the cloud's user, adding the user if new, and wakes the heavy worker
async fn create_booking(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    let body = body::read(request)?;
    check_online(device).await?;
    let user_id = verify_cloud_user(device, request).await?;
    let (start, end) = read_booking_times(body)?;
    get_or_create_user(device, &user_id).await?;
    let booking =
        qrace_runner_bookings::book(&device.db, &device.settings, user_id, start, end).await?;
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
    let times = read_booking_times(body)?;
    let is_admin = check_is_admin(device, request, &user_id).await?;
    let booking = qrace_runner_bookings::change(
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
    qrace_runner_bookings::cancel(&device.db, &device.settings, booking_id, &user_id, is_admin)
        .await?;
    device.wake_heavy_worker();
    success(format!("Booking of id {booking_id} cancelled"))
}

/// A page of everyone's bookings of the device, filtered as the query asks
async fn view_bookings(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_cloud_user(device, request).await?;
    let filters = read_booking_query(request)?;
    let data = qrace_runner_bookings::list(&device.db, device.name(), &filters).await?;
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
    })
}

/// The start and end that a booking is to have
fn read_booking_times(body: Option<Json>) -> Result<(DateTime<Utc>, DateTime<Utc>), ApiError> {
    let mut fields = Fields::of(body)?;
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
    let is_admin = is_cloud_admin(request);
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
