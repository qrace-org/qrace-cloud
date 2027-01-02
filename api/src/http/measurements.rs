// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! What a job measured, one measurement at a time, for a page that draws it.

use std::path::PathBuf;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use serde::Serialize;
use tokio::sync::Semaphore;
use utoipa::ToSchema;

use super::Shared;
use super::caller::SignedIn;
use crate::error::{ApiError, ErrorBody};
use crate::services::jobs::{self, Data, Job, JobError, list_measurements, read_measurement};

/// A large file takes seconds of a processor's time, so that few are read at once.
static READERS: Semaphore = Semaphore::const_new(2);

/// A measurement of a circuit.
#[derive(Serialize, ToSchema)]
pub struct Measurement {
    /// Its name in the file of the job, as `circuit0_measurement1`.
    name: String,
    /// The name of its circuit, or how it begins.
    circuit: String,
    /// The place of its circuit in the job, from 0.
    circuit_index: usize,
    /// The qubit of the device, as `q12`.
    qubit: String,
    /// The classical bit that it is measured into.
    clbit: u64,
}

/// What was measured: a point of the plane for each shot, their mean, or a signal over time.
#[derive(Serialize, ToSchema)]
pub struct Signal {
    i: Vec<f32>,
    q: Vec<f32>,
    /// How many the file has.
    count: u64,
    /// Each so many-th of them is here, from the first on.
    stride: u64,
    /// The seconds between two values, if it is a signal over time.
    #[serde(skip_serializing_if = "Option::is_none")]
    step: Option<f64>,
}

impl From<jobs::Measurement> for Measurement {
    fn from(measurement: jobs::Measurement) -> Self {
        Self {
            name: measurement.name,
            circuit: measurement.circuit,
            circuit_index: measurement.circuit_index,
            qubit: format!("q{}", measurement.qubit),
            clbit: measurement.clbit,
        }
    }
}

/// Lists the measurements of a job's circuits, in the order in which they were made.
#[utoipa::path(
    get,
    path = "/jobs/{id}/measurements",
    tag = "jobs",
    params(("id" = String, Path)),
    responses(
        (status = 200, body = Vec<Measurement>),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 410, body = ErrorBody),
        (status = 423, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn list(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Path(id): Path<String>,
) -> Result<Json<Vec<Measurement>>, ApiError> {
    let job = shared.find_job(&signed_in, &id).await?;
    let key = shared.open_job_key(&signed_in, &job).await?;
    let path = shared.keep_data(&job).await?;
    let measurements = read(move || list_measurements(&path, key.as_ref())).await?;
    Ok(Json(measurements.into_iter().map(Into::into).collect()))
}

/// Gets what was measured, thinned out to some thousand shots. The file of the job has them all.
#[utoipa::path(
    get,
    path = "/jobs/{id}/measurements/{name}",
    tag = "jobs",
    params(("id" = String, Path), ("name" = String, Path)),
    responses(
        (status = 200, body = Signal),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 410, body = ErrorBody),
        (status = 423, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub async fn get(
    State(shared): State<Arc<Shared>>,
    signed_in: SignedIn,
    Path((id, name)): Path<(String, String)>,
) -> Result<Json<Signal>, ApiError> {
    let job = shared.find_job(&signed_in, &id).await?;
    let key = shared.open_job_key(&signed_in, &job).await?;
    let path = shared.keep_data(&job).await?;
    let signal = read(move || read_measurement(&path, key.as_ref(), &name)).await?;
    Ok(Json(Signal {
        i: signal.i,
        q: signal.q,
        count: signal.count,
        stride: signal.stride,
        step: signal.step,
    }))
}

impl Shared {
    /// Has the file of what a job measured here, from its device if need be, and says where it is.
    async fn keep_data(&self, job: &Job) -> Result<PathBuf, ApiError> {
        if job.data == Data::Remote
            && let Some(download) = self.courier.fetch_data(&job.device, &job.id).await?
        {
            download.wait().await?;
        }
        if self.jobs.get(&job.id).await?.data != Data::Kept {
            return Err(ApiError::NotFound("data of this job"));
        }
        Ok(self.job_files.data_of(&job.id, job.is_encrypted()))
    }
}

/// Reads a file on a thread of its own, after those that came before. The turn lasts as long as that, also if the one who asked
/// hangs up.
async fn read<T: Send + 'static>(
    act: impl FnOnce() -> Result<T, JobError> + Send + 'static,
) -> Result<T, ApiError> {
    let turn = READERS.acquire().await.expect("nobody closes it");
    let result = tokio::task::spawn_blocking(move || {
        let _turn = turn;
        act()
    });
    Ok(result
        .await
        .map_err(|error| ApiError::Files(error.to_string()))??)
}
