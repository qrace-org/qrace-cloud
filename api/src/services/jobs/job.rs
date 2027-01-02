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

//! What a job is, and what its device tells of it.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use utoipa::ToSchema;

/// How far a job is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    /// It waits for its turn.
    Pending,
    Executing,
    Successful,
    Failed,
    Cancelled,
}

/// Where the file with the circuits of a job is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// Its program has yet to send it.
    Awaited,
    /// The cloud alone has it: the device never got it, refused it or was deleted. Such a job has ended.
    Kept,
    /// It was sent, and the device has yet to say that it has it.
    Sent,
    /// The device has it.
    Delivered,
}

/// Where the file of what a job measured is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Data {
    /// There is none, or none yet.
    None,
    /// The runner of the device has it.
    Remote,
    /// The cloud has it.
    Kept,
    /// The runner had it no more or its device was deleted, or it is longer than what is kept.
    Missing,
}

/// The file of a project that a job ran, and what it was then.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct JobSource {
    pub file_id: String,
    pub version_id: String,
}

/// A job, as the database has it.
#[derive(Debug, Clone)]
pub struct Job {
    pub id: String,
    pub device: String,
    /// None once the project is gone.
    pub project_id: Option<String>,
    /// None once the user is gone.
    pub user_id: Option<String>,
    /// The calibration that its circuits were made for, as its program says.
    pub calibration_date: Option<String>,
    /// Whether it may have pulses of its own.
    pub is_pulse_allowed: bool,
    pub shape: JobShape,
    /// Empty if its circuits are from elsewhere, or if the file or the version is gone.
    pub source: Option<JobSource>,
    pub status: JobStatus,
    /// Why it failed or was cancelled.
    pub reason: Option<String>,
    /// A [`JobResult`], as its device wrote it. Lists leave it out.
    pub result: Option<Box<RawValue>>,
    pub timestamps: Option<Timestamps>,
    /// The time that it took of its project, once that is known.
    pub qpu_seconds: Option<f64>,
    pub delivery: Delivery,
    pub data: Data,
    pub created_at: DateTime<Utc>,
    /// When its device last told of it.
    pub updated_at: DateTime<Utc>,
}

/// What the circuits of a job are like. What its program did not say is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobShape {
    /// The name of the first one. The statistics leave it out.
    pub circuit_name: Option<String>,
    pub circuit_count: Option<i64>,
    pub shots: Option<i64>,
    pub meas_level: Option<i64>,
    pub meas_return: Option<String>,
}

/// What a device tells of a job.
#[derive(Debug, Deserialize)]
pub struct JobUpdate {
    pub job_id: String,
    pub status: JobStatus,
    pub failure_reason: Option<String>,
    pub cancellation_reason: Option<String>,
    /// A [`JobResult`]. It may be long, so it is kept as it came.
    pub result: Option<Box<RawValue>>,
    pub timestamps: Option<Timestamps>,
    /// The seconds that it ran, once it has.
    pub actual_duration: Option<f64>,
}

/// What a job measured.
// For the description of the API only.
#[derive(Debug, Serialize, ToSchema)]
pub struct JobResult {
    /// Of each circuit, the bits of each shot as a number in hexadecimal, such as `0x3`. At level 1, instead, the points
    /// `[I, Q]` of each shot, one for each bit that was measured; at level 0, the signal of each bit, a point for each
    /// nanosecond.
    #[schema(value_type = Vec<Object>)]
    pub memory: Option<Box<RawValue>>,
    pub shots: Option<u64>,
    /// 0 for the raw signal, 1 for points in the IQ plane, 2 for bits.
    #[schema(minimum = 0, maximum = 2)]
    pub meas_level: Option<u8>,
    /// `single` for each shot, or `avg` for their mean.
    pub meas_return: Option<String>,
    pub circuits: Option<Vec<ResultCircuit>>,
}

/// What is known of a circuit that was run.
#[derive(Debug, Serialize, ToSchema)]
pub struct ResultCircuit {
    pub name: String,
    pub num_clbits: u64,
}

/// When each stage of a job began and ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Timestamps {
    pub registration: Option<Stage>,
    pub pre_processing: Option<Stage>,
    pub execution: Option<Stage>,
    pub post_processing: Option<Stage>,
    #[serde(rename = "final")]
    pub last: Option<Stage>,
}

/// When a stage of a job began and ended, in ISO 8601.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Stage {
    pub started: Option<String>,
    pub finished: Option<String>,
}

impl JobStatus {
    /// Whether nothing more happens to the job.
    #[must_use]
    pub fn has_ended(self) -> bool {
        matches!(self, Self::Successful | Self::Failed | Self::Cancelled)
    }

    /// The word for it, in the database and in the API.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Executing => "executing",
            Self::Successful => "successful",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    /// The one that a word is for, if there is any.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        let all = [
            Self::Pending,
            Self::Executing,
            Self::Successful,
            Self::Failed,
            Self::Cancelled,
        ];
        all.into_iter().find(|status| status.name() == name)
    }
}

impl Delivery {
    /// Whether the device may have the job.
    pub(crate) fn is_begun(self) -> bool {
        matches!(self, Self::Sent | Self::Delivered)
    }

    /// The word for it in the database.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Awaited => "awaited",
            Self::Kept => "kept",
            Self::Sent => "sent",
            Self::Delivered => "delivered",
        }
    }

    /// The one that a word is for, if there is any.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        let all = [Self::Awaited, Self::Kept, Self::Sent, Self::Delivered];
        all.into_iter().find(|delivery| delivery.name() == name)
    }
}

impl Data {
    /// The word for it in the database.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Remote => "remote",
            Self::Kept => "kept",
            Self::Missing => "missing",
        }
    }

    /// The one that a word is for, if there is any.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        let all = [Self::None, Self::Remote, Self::Kept, Self::Missing];
        all.into_iter().find(|data| data.name() == name)
    }
}
