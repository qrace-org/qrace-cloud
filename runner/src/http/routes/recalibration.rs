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

//! The device's recalibration and its recalibration recipes, which only the cloud's admins see and
//! schedule

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Serialize, Serializer};

use crate::http::device::Device;
use crate::http::middleware::auth::{check_online, verify_cloud_admin, verify_device_admin};
use crate::http::reply::{ApiError, Reply, conflict, model, not_found, success};
use crate::http::request::Request;
use crate::http::request::body::Query;
use crate::http::router::{Route, routes};
use crate::libs::config::datetime::format_utc;
use crate::libs::config::device_parameters::Recipe;
use crate::libs::validation::values::{to_datetime, to_float};
use crate::services::recalibration;
use crate::services::recalibration::{CancelOutcome, Recalibration};

pub(super) const ROUTES: &[Route] = routes![
    POST "/recalibration/init" => schedule_full(device, request),
    POST "/recalibration/cancel" => stop_schedule(device, request),
    GET "/recalibration/recipes" => view_recipes(device, request),
    POST "/recalibration/recipes/{name}/run" => run_recipe(device, request, name),
    GET "/recalibration/runs" => view_runs(device, request),
    GET "/recalibration/runs/{run_id}/nodes" => view_nodes(device, request, run_id),
    GET "/recalibration/runs/{run_id}/nodes/{place}/results" => view_results(device, request, run_id, place),
    POST "/recalibration/runs/{run_id}/cancel" => cancel_run(device, request, run_id),
];

/// A configured recipe
#[derive(Serialize)]
struct RecipeView {
    name: String,
    label: String,
    nodes: Vec<String>,
    trigger: &'static str,
    interval: Option<i64>,
    /// when it next runs on its schedule
    #[serde(serialize_with = "serialize_time")]
    next_run_at: Option<DateTime<Utc>>,
}

/// One recalibration of the device
#[derive(Serialize)]
struct Run {
    id: String,
    recipe: Option<String>,
    status: String,
    #[serde(serialize_with = "serialize_time")]
    due_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "serialize_time")]
    started_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "serialize_time")]
    ended_at: Option<DateTime<Utc>>,
    interval: Option<f64>,
    error: Option<String>,
    is_cancel_requested: bool,
}

impl From<Recalibration> for Run {
    fn from(recalibration: Recalibration) -> Self {
        Self {
            id: recalibration.id,
            recipe: recalibration.recipe,
            status: recalibration.status,
            due_at: Some(recalibration.due_at),
            started_at: recalibration.started_at,
            ended_at: recalibration.ended_at,
            interval: recalibration.interval,
            error: recalibration.error,
            is_cancel_requested: recalibration.is_cancel_requested,
        }
    }
}

/// Schedules the full recalibration from now, at the device's default interval, unless the
/// query says otherwise
async fn schedule_full(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_device_admin(device, request).await?;
    check_online(device).await?;
    let mut query = Query::of(request);
    let due_at = query.read("start_timestamp", to_datetime);
    let interval = query.read("interval", to_float);
    query.finish()?;
    let due_at = due_at.map_or_else(Utc::now, |time| time.to_utc());
    let interval = interval.unwrap_or(device.settings.default_recalibration_interval);
    recalibration::schedule_next(&device.db, &device.settings, due_at, interval).await?;
    success(None)
}

/// Takes the full recalibration off its schedule
async fn stop_schedule(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_device_admin(device, request).await?;
    check_online(device).await?;
    recalibration::stop(&device.db, device.name()).await?;
    success(None)
}

/// The configured recipes, in the order of their names
async fn view_recipes(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_cloud_admin(device, request).await?;
    let next_runs = recalibration::next_runs(&device.db, device.name()).await?;
    let views: Vec<RecipeView> = device
        .runner_config
        .recipes
        .iter()
        .map(|(name, recipe)| get_recipe_view(name, recipe, &next_runs))
        .collect();
    model(&views)
}

/// Queues a run of the recipe, due now and not repeating
async fn run_recipe(device: &Device, request: &Request, name: &str) -> Result<Reply, ApiError> {
    verify_device_admin(device, request).await?;
    check_online(device).await?;
    if !device.runner_config.recipes.contains_key(name) {
        return Err(not_found(format!("recipe '{name}' is not configured")));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let is_queued =
        recalibration::queue_run(&device.db, device.name(), &id, name, Utc::now()).await?;
    if !is_queued {
        let message = format!("recipe '{name}' already has a run queued or under way");
        return Err(conflict(message));
    }
    device.wake_heavy_worker();
    let queued = recalibration::find(&device.db, device.name(), &id).await?;
    let queued = queued.ok_or_else(|| get_missing_run_error(&id))?;
    model(&Run::from(queued))
}

/// The device's recalibrations, full ones and recipes', the latest due first
async fn view_runs(device: &Device, request: &Request) -> Result<Reply, ApiError> {
    verify_cloud_admin(device, request).await?;
    let recalibrations = recalibration::list(&device.db, device.name()).await?;
    let runs: Vec<Run> = recalibrations.into_iter().map(Run::from).collect();
    model(&runs)
}

/// How the nodes of a recalibration go, in order; none until it starts
async fn view_nodes(device: &Device, request: &Request, run_id: &str) -> Result<Reply, ApiError> {
    verify_cloud_admin(device, request).await?;
    let nodes = recalibration::find_nodes(&device.db, device.name(), run_id).await?;
    model(&nodes.ok_or_else(|| get_missing_run_error(run_id))?)
}

/// What the node at a place of a recalibration, from 0, found; nothing until it has ended
async fn view_results(
    device: &Device,
    request: &Request,
    run_id: &str,
    place: &str,
) -> Result<Reply, ApiError> {
    verify_cloud_admin(device, request).await?;
    let nodes = recalibration::find_nodes(&device.db, device.name(), run_id).await?;
    let count = nodes.ok_or_else(|| get_missing_run_error(run_id))?.len();
    let place = place.parse().ok().filter(|place| *place < count);
    let place =
        place.ok_or_else(|| not_found(format!("no such node of recalibration {run_id}")))?;
    model(&recalibration::list_results(&device.db, run_id, place).await?)
}

/// Cancels a recalibration that is scheduled, or asks the worker to stop one under way
async fn cancel_run(device: &Device, request: &Request, run_id: &str) -> Result<Reply, ApiError> {
    verify_device_admin(device, request).await?;
    let outcome = recalibration::cancel(&device.db, device.name(), run_id, Utc::now()).await?;
    match outcome {
        CancelOutcome::Cancelled(recalibration) => model(&Run::from(recalibration)),
        CancelOutcome::AlreadyEnded => {
            let message = format!("recalibration {run_id} has already ended");
            Err(conflict(message))
        }
        CancelOutcome::NotFound => Err(get_missing_run_error(run_id)),
    }
}

/// The recipe as the API shows it
fn get_recipe_view(
    name: &str,
    recipe: &Recipe,
    next_runs: &BTreeMap<String, DateTime<Utc>>,
) -> RecipeView {
    // a manual recipe has no schedule, whatever rows are left of one it had
    let next_run_at = match recipe.interval {
        Some(_) => next_runs.get(name).copied(),
        None => None,
    };
    RecipeView {
        name: name.to_owned(),
        label: recipe.label.clone(),
        nodes: recipe.nodes.clone(),
        trigger: recipe.trigger(),
        interval: recipe.interval,
        next_run_at,
    }
}

/// The answer for a recalibration the device does not have
fn get_missing_run_error(id: &str) -> ApiError {
    not_found(format!("recalibration {id} not found"))
}

/// Writes a time as the API shows it, in UTC, or null
fn serialize_time<S: Serializer>(
    time: &Option<DateTime<Utc>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    time.map(format_utc).serialize(serializer)
}
