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

//! What administrators have the runners do with their devices: switch them off and on, and calibrate them again.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use url::form_urlencoded::Serializer;
use utoipa::ToSchema;

use super::Shared;
use super::body::Body;
use super::caller::{Admin, read_id};
use super::page::{Page, Part};
use crate::error::{ApiError, ErrorBody};
use crate::services::devices::Request;

/// Whether a device is to take jobs.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Switch {
    is_on: bool,
}

/// A calibration of a device, that is to come, under way or over.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Recalibration {
    id: String,
    /// The part of a whole calibration that it is, by its name. A whole one has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    recipe: Option<String>,
    /// `scheduled`, `started`, `finished`, `failed` or `cancelled`.
    status: String,
    due_at: Option<DateTime<Utc>>,
    started_at: Option<DateTime<Utc>>,
    ended_at: Option<DateTime<Utc>>,
    /// The seconds after which it comes again, if it does.
    interval: Option<f64>,
    /// Why it failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    /// Whether it was told to stop, and is yet to.
    is_cancel_requested: bool,
}

/// A step of a calibration, which finds some of the values of the qubits or the couplers.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RecalibrationNode {
    name: String,
    status: RecalibrationNodeStatus,
    /// Whether it calibrates qubits or couplers.
    element: ElementKind,
    /// The nodes that it runs after, by their places in the calibration, from 0.
    depends_on: Vec<usize>,
    /// The values of the device that it sets, as `clock_freqs:f01`. One that only measures has none.
    stores: Vec<String>,
    /// The qubits or the couplers it is for, once it has started.
    elements: Vec<String>,
    /// Those of them that it did not calibrate.
    failed: Vec<String>,
    started_at: Option<DateTime<Utc>>,
    ended_at: Option<DateTime<Utc>>,
}

/// How a step of a calibration goes.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum RecalibrationNodeStatus {
    Scheduled,
    Started,
    /// It calibrated at least one qubit or coupler.
    Finished,
    /// It calibrated none.
    Failed,
    Cancelled,
    /// It did not run, as every qubit or coupler had failed a step before it, or as the calibration ended first.
    Skipped,
}

/// What a step of a calibration is for.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ElementKind {
    Qubit,
    Coupler,
}

/// What a step of a calibration found of a qubit or a coupler.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RecalibrationResult {
    /// The name of the qubit or the coupler.
    element: String,
    /// Why it is not calibrated.
    error: Option<String>,
    values: Vec<FoundValue>,
    /// What was measured. There is nothing if it does not fit a few lines, as that of two long sweeps.
    sweep: Option<Sweep>,
    /// The single shots that the qubit's states are told apart by, if the step looks for that.
    shots: Option<Shots>,
}

/// A value that a step of a calibration found.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct FoundValue {
    name: String,
    value: f64,
    /// Its standard error, if the fit knows it.
    error: Option<f64>,
    /// `Hz`, `s`, `A`, `°`, or nothing for a number alone.
    unit: String,
    /// The value of the device that it is now, as `clock_freqs:f01`. There is nothing if it only describes the fit.
    stored_as: Option<String>,
}

/// What was measured at each point of a sweep.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Sweep {
    /// What is swept, as `ro_frequencies`.
    name: String,
    unit: String,
    points: Vec<f64>,
    /// One, or one for each value of what else is swept.
    lines: Vec<Line>,
    /// The qubit whose share of shots in a state is measured. There is nothing if what is measured is a signal.
    qubit: Option<String>,
}

/// A line of what was measured, with a value at each point of its sweep.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Line {
    /// What else is swept, and its value here.
    at: Vec<Setting>,
    measured: Vec<f64>,
    /// The curve that was fitted, if there is one.
    fitted: Option<Vec<f64>>,
}

/// A value of what else is swept.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Setting {
    name: String,
    value: f64,
    unit: String,
}

/// Single shots of a qubit that was prepared in each state, in the IQ plane.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Shots {
    states: Vec<StateShots>,
    /// The lines that part the states, each from a point to another.
    boundaries: Vec<[[f64; 2]; 2]>,
}

/// Single shots of a qubit that was prepared in a state.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct StateShots {
    state: u8,
    /// I and Q of each.
    points: Vec<[f64; 2]>,
}

/// When a device is calibrated as a whole.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    /// The first time. Now, if it is left out.
    starts_at: Option<DateTime<Utc>>,
    /// The seconds after which it comes again, or 0 for once. If it is left out, the device has its own.
    #[schema(minimum = 0)]
    interval: Option<f64>,
}

/// A part of a whole calibration that a device can do on its own.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Recipe {
    name: String,
    /// Its name for people.
    label: String,
    /// What it calibrates, in order.
    nodes: Vec<String>,
    /// The seconds after which it comes again, if it does.
    interval: Option<f64>,
    next_run_at: Option<DateTime<Utc>>,
}

/// Switches a device off, so that it takes no jobs, or on again.
#[utoipa::path(
    put,
    path = "/devices/{name}/switch",
    tag = "upkeep",
    params(("name" = String, Path)),
    request_body = Switch,
    responses(
        (status = 204, description = "Done"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn switch_device(
    State(shared): State<Arc<Shared>>,
    admin: Admin,
    Path(name): Path<String>,
    Body(switch): Body<Switch>,
) -> Result<StatusCode, ApiError> {
    let (path, action) = match switch.is_on {
        true => ("/switch/on", "switch-on"),
        false => ("/switch/off", "switch-off"),
    };
    shared
        .order(&name, &admin, Request::new("POST", path), action)
        .await
}

/// Lists the calibrations of a device, those that are due last first.
#[utoipa::path(
    get,
    path = "/devices/{name}/recalibrations",
    tag = "upkeep",
    params(("name" = String, Path), Part),
    responses(
        (status = 200, body = Page<Recalibration>),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn list_recalibrations(
    State(shared): State<Arc<Shared>>,
    admin: Admin,
    Path(name): Path<String>,
    part: Part,
) -> Result<Json<Page<Recalibration>>, ApiError> {
    let request = Request::new("GET", "/recalibration/runs");
    let answer = shared.ask_device(&name, &admin.into(), request).await?;
    let all: Vec<Recalibration> = answer.read_json().await?;
    Ok(Json(part.cut(all)))
}

/// Lists what a calibration calibrates, in order. There is nothing until it has started.
#[utoipa::path(
    get,
    path = "/devices/{name}/recalibrations/{id}/nodes",
    tag = "upkeep",
    params(("name" = String, Path), ("id" = String, Path)),
    responses(
        (status = 200, body = Vec<RecalibrationNode>),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn list_recalibration_nodes(
    State(shared): State<Arc<Shared>>,
    admin: Admin,
    Path((name, id)): Path<(String, String)>,
) -> Result<Json<Vec<RecalibrationNode>>, ApiError> {
    let id = read_id(&id, "such recalibration")?;
    let request = Request::new("GET", format!("/recalibration/runs/{id}/nodes"));
    let answer = shared.ask_device(&name, &admin.into(), request).await?;
    Ok(Json(answer.read_json().await?))
}

/// Lists what a step of a calibration found, of each qubit or coupler. There is nothing until it has ended.
#[utoipa::path(
    get,
    path = "/devices/{name}/recalibrations/{id}/nodes/{place}/results",
    tag = "upkeep",
    params(
        ("name" = String, Path),
        ("id" = String, Path),
        ("place" = usize, Path, description = "The step's place in the calibration, from 0")
    ),
    responses(
        (status = 200, body = Vec<RecalibrationResult>),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn list_recalibration_results(
    State(shared): State<Arc<Shared>>,
    admin: Admin,
    Path((name, id, place)): Path<(String, String, usize)>,
) -> Result<Json<Vec<RecalibrationResult>>, ApiError> {
    let id = read_id(&id, "such recalibration")?;
    let path = format!("/recalibration/runs/{id}/nodes/{place}/results");
    let request = Request::new("GET", path);
    let answer = shared.ask_device(&name, &admin.into(), request).await?;
    Ok(Json(answer.read_json().await?))
}

/// Says when a device is calibrated as a whole, in place of what was said before.
#[utoipa::path(
    put,
    path = "/devices/{name}/recalibration-schedule",
    tag = "upkeep",
    params(("name" = String, Path)),
    request_body = Schedule,
    responses(
        (status = 204, description = "Done"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn schedule_recalibration(
    State(shared): State<Arc<Shared>>,
    admin: Admin,
    Path(name): Path<String>,
    Body(schedule): Body<Schedule>,
) -> Result<StatusCode, ApiError> {
    let query = write_query(&schedule)?;
    let request = Request::new("POST", format!("/recalibration/init?{query}"));
    shared
        .order(&name, &admin, request, "schedule-recalibration")
        .await
}

/// Calibrates a device as a whole no more, until it is told when again.
#[utoipa::path(
    delete,
    path = "/devices/{name}/recalibration-schedule",
    tag = "upkeep",
    params(("name" = String, Path)),
    responses(
        (status = 204, description = "Done"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn stop_recalibration(
    State(shared): State<Arc<Shared>>,
    admin: Admin,
    Path(name): Path<String>,
) -> Result<StatusCode, ApiError> {
    let request = Request::new("POST", "/recalibration/cancel");
    shared
        .order(&name, &admin, request, "stop-recalibration")
        .await
}

/// Cancels a calibration, or stops it if it is under way.
#[utoipa::path(
    post,
    path = "/devices/{name}/recalibrations/{id}/cancel",
    tag = "upkeep",
    params(("name" = String, Path), ("id" = String, Path)),
    responses(
        (status = 204, description = "Done"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn cancel_recalibration(
    State(shared): State<Arc<Shared>>,
    admin: Admin,
    Path((name, id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let id = read_id(&id, "such recalibration")?;
    let request = Request::new("POST", format!("/recalibration/runs/{id}/cancel"));
    shared
        .order(&name, &admin, request, "cancel-recalibration")
        .await
}

/// Lists the parts of a whole calibration that a device can do on their own.
#[utoipa::path(
    get,
    path = "/devices/{name}/recipes",
    tag = "upkeep",
    params(("name" = String, Path)),
    responses(
        (status = 200, body = Vec<Recipe>),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn list_recipes(
    State(shared): State<Arc<Shared>>,
    admin: Admin,
    Path(name): Path<String>,
) -> Result<Json<Vec<Recipe>>, ApiError> {
    Ok(Json(shared.find_recipes(&name, &admin).await?))
}

/// Has a device do a part of a calibration as soon as it has no job to run.
#[utoipa::path(
    post,
    path = "/devices/{name}/recipes/{recipe}/run",
    tag = "upkeep",
    params(("name" = String, Path), ("recipe" = String, Path)),
    responses(
        (status = 204, description = "Done"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn run_recipe(
    State(shared): State<Arc<Shared>>,
    admin: Admin,
    Path((name, recipe)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    // Only a name that the runner gave goes into the path of what is asked of it.
    let recipes = shared.find_recipes(&name, &admin).await?;
    if !recipes.iter().any(|known| known.name == recipe) {
        return Err(ApiError::NotFound("such recipe"));
    }
    let request = Request::new("POST", format!("/recalibration/recipes/{recipe}/run"));
    shared.order(&name, &admin, request, "run-recipe").await
}

impl Shared {
    /// Has a device do something for an administrator, and notes who it was.
    async fn order(
        &self,
        device: &str,
        admin: &Admin,
        request: Request,
        action: &str,
    ) -> Result<StatusCode, ApiError> {
        let answer = self
            .ask_device(device, &admin.clone().into(), request)
            .await?;
        answer.read_success().await?;
        self.note(&admin.0, action, device).await?;
        Ok(StatusCode::NO_CONTENT)
    }

    /// Asks a device for its recipes.
    async fn find_recipes(&self, device: &str, admin: &Admin) -> Result<Vec<Recipe>, ApiError> {
        let request = Request::new("GET", "/recalibration/recipes");
        let answer = self
            .ask_device(device, &admin.clone().into(), request)
            .await?;
        Ok(answer.read_json().await?)
    }
}

/// The query of a runner's schedule.
fn write_query(schedule: &Schedule) -> Result<String, ApiError> {
    let mut query = Serializer::new(String::new());
    if let Some(time) = schedule.starts_at {
        let time = time.to_rfc3339_opts(SecondsFormat::Millis, true);
        query.append_pair("start_timestamp", &time);
    }
    if let Some(interval) = schedule.interval {
        if interval < 0.0 {
            return Err(ApiError::Invalid("interval is 0 or more".to_owned()));
        }
        query.append_pair("interval", &interval.to_string());
    }
    Ok(query.finish())
}
