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
//! How the devices are used, for a program that keeps statistics.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::Shared;
use super::body::Body;
use super::caller::{Admin, Caller};
use super::users::User;
use crate::error::{ApiError, ErrorBody};
use crate::services::jobs;
use crate::services::jobs::{JobStatus, Timestamps};

const MAX_ROWS: i64 = 1000;

/// What a job did, but neither whose it was nor what it ran.
#[derive(Debug, Serialize, ToSchema)]
pub struct JobStatistics {
    job_id: String,
    /// Stands for the user, and for the same one in every row. Left out once the user is gone, and for one who does not want
    /// to be told apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    /// Stands for the project, and is left out where the user is.
    #[serde(skip_serializing_if = "Option::is_none")]
    project: Option<String>,
    device: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    calibration_date: Option<String>,
    status: JobStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    circuit_count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shots: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    meas_level: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    meas_return: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    timestamps: Option<Timestamps>,
    #[serde(skip_serializing_if = "Option::is_none")]
    qpu_seconds: Option<f64>,
    created_at: DateTime<Utc>,
    /// Begin the next list here.
    changed_at: DateTime<Utc>,
}

/// Where to go on.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Place {
    /// The `changed_at` of the last job that is known already. All of them if it is left out.
    #[serde(default)]
    since: DateTime<Utc>,
    /// The `job_id` of that job.
    #[serde(default)]
    after: String,
    /// How many to give.
    #[serde(default = "get_default_limit")]
    #[param(minimum = 1, maximum = 1000, default = 200)]
    limit: i64,
}

/// Whether to be told apart in the statistics.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StatisticsChoice {
    is_in_statistics: bool,
}

/// Lists what the jobs did, in the order in which they last changed. For administrators.
///
/// A program that keeps statistics asks again from the last row of its last answer. It then gets each job once more after
/// every change, and misses none. A change is there after ten seconds.
#[utoipa::path(
    get,
    path = "/statistics/jobs",
    tag = "statistics",
    params(Place),
    responses(
        (status = 200, body = Vec<JobStatistics>),
        (status = 403, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn list_job_statistics(
    State(shared): State<Arc<Shared>>,
    _: Admin,
    Query(place): Query<Place>,
) -> Result<Json<Vec<JobStatistics>>, ApiError> {
    if !(1..=MAX_ROWS).contains(&place.limit) {
        return Err(ApiError::Invalid(format!("limit is from 1 to {MAX_ROWS}")));
    }
    let rows = shared
        .jobs
        .list_statistics(place.since, &place.after, place.limit)
        .await?;
    Ok(Json(rows.into_iter().map(JobStatistics::from).collect()))
}

/// Chooses whether the statistics tell which jobs are of the same user, for one's own.
#[utoipa::path(
    put,
    path = "/me/statistics",
    tag = "statistics",
    request_body = StatisticsChoice,
    responses((status = 200, body = User), (status = 401, body = ErrorBody))
)]
pub async fn choose_statistics(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
    Body(choice): Body<StatisticsChoice>,
) -> Result<Json<User>, ApiError> {
    let id = &caller.user.id;
    shared
        .users
        .set_in_statistics(id, choice.is_in_statistics)
        .await?;
    Ok(Json(shared.show_user(shared.users.get(id).await?).await?))
}

impl From<jobs::JobStatistics> for JobStatistics {
    fn from(row: jobs::JobStatistics) -> Self {
        Self {
            job_id: row.job_id,
            user: row.user,
            project: row.project,
            device: row.device,
            // A program may write anything there, a name too.
            calibration_date: row.calibration_date.filter(|text| is_time(text)),
            status: row.status,
            circuit_count: row.shape.circuit_count,
            shots: row.shape.shots,
            meas_level: row.shape.meas_level,
            meas_return: row.shape.meas_return,
            timestamps: row.timestamps,
            qpu_seconds: row.qpu_seconds,
            created_at: row.created_at,
            changed_at: row.changed_at,
        }
    }
}

/// Whether a text is a time as a device writes one, with or without its zone.
fn is_time(text: &str) -> bool {
    DateTime::parse_from_rfc3339(text).is_ok() || text.parse::<NaiveDateTime>().is_ok()
}

fn get_default_limit() -> i64 {
    200
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_time_is_told_as_one() {
        for time in [
            "2026-01-01T00:00:00Z",
            "2026-12-23T00:00:00",
            "2026-12-23T00:00:00.123456+01:00",
        ] {
            assert!(is_time(time), "{time}");
        }
        for other in ["Ada", "ada@example.com", "2026-01-01T00:00:00Z Ada", ""] {
            assert!(!is_time(other), "{other}");
        }
    }
}
