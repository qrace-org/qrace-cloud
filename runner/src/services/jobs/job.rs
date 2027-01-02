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

//! A job, as its row and the API keep it

use chrono::{DateTime, FixedOffset, NaiveDateTime, Timelike};
use serde::de::Error as _;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const STAGES: [(Stage, &str); 10] = [
    (Stage::RegQ, "REG_Q"),
    (Stage::RegW, "REG_W"),
    (Stage::PreProcQ, "PRE_PROC_Q"),
    (Stage::PreProcW, "PRE_PROC_W"),
    (Stage::ExecQ, "EXEC_Q"),
    (Stage::ExecW, "EXEC_W"),
    (Stage::PstProcQ, "PST_PROC_Q"),
    (Stage::PstProcW, "PST_PROC_W"),
    (Stage::FinalQ, "FINAL_Q"),
    (Stage::FinalW, "FINAL_W"),
];

/// Where a job is in the chain that runs it
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    RegQ,
    RegW,
    PreProcQ,
    PreProcW,
    ExecQ,
    ExecW,
    PstProcQ,
    PstProcW,
    FinalQ,
    FinalW,
}

impl Stage {
    /// The stage's name, as the job's row keeps it
    pub fn name(self) -> &'static str {
        STAGES[self as usize].1
    }
}

impl Serialize for Stage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(*self as u8)
    }
}

// `'de` is serde's: the lifetime of the text read from, which a `Stage` keeps nothing of
impl<'de> Deserialize<'de> for Stage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let number = usize::deserialize(deserializer)?;
        STAGES
            .get(number)
            .map(|(stage, _)| *stage)
            .ok_or_else(|| D::Error::custom(format!("{number} is not a stage")))
    }
}

/// The overall status of a job, coarser than its stage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    #[default]
    Pending,
    Executing,
    Failed,
    Successful,
    Cancelled,
}

impl JobStatus {
    /// Every status, in the Python backend's order
    pub const ALL: [Self; 5] = [
        Self::Pending,
        Self::Executing,
        Self::Failed,
        Self::Successful,
        Self::Cancelled,
    ];

    /// The status as the job's row and the API write it
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Executing => "executing",
            Self::Failed => "failed",
            Self::Successful => "successful",
            Self::Cancelled => "cancelled",
        }
    }

    /// Whether a job of this status has ended, and cannot change status
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Failed | Self::Successful | Self::Cancelled)
    }
}

/// When a stage of a job started and finished, as ISO strings
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct TimestampPair {
    #[serde(default)]
    pub started: Option<String>,
    #[serde(default)]
    pub finished: Option<String>,
}

impl Serialize for TimestampPair {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let start = parse_iso_time::<S::Error>(self.started.as_ref())?;
        let finish = parse_iso_time::<S::Error>(self.finished.as_ref())?;
        let mut pair = serializer.serialize_struct("TimestampPair", 4)?;
        pair.serialize_field("started", &self.started)?;
        pair.serialize_field("finished", &self.finished)?;
        pair.serialize_field("start_timestamp", &start.map(|time| time.format()))?;
        pair.serialize_field("finish_timestamp", &finish.map(|time| time.format()))?;
        pair.end()
    }
}

/// The times of a job's stages
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timestamps {
    pub registration: Option<TimestampPair>,
    pub pre_processing: Option<TimestampPair>,
    pub execution: Option<TimestampPair>,
    pub post_processing: Option<TimestampPair>,
    #[serde(rename = "final")]
    pub final_: Option<TimestampPair>,
}

/// A job's measurements: the bit strings of its shots, or their IQ points
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Memory {
    Hex(Vec<Vec<String>>),
    Iq(Vec<Vec<Vec<Vec<f64>>>>),
}

impl Default for Memory {
    fn default() -> Self {
        Self::Hex(Vec::new())
    }
}

/// What a job's result needs of one of its circuits
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobResultCircuit {
    pub name: String,
    pub num_clbits: i64,
}

/// The results of a job
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct JobResult {
    pub memory: Memory,
    pub shots: Option<i64>,
    pub meas_level: Option<i64>,
    pub meas_return: Option<String>,
    pub circuits: Option<Vec<JobResultCircuit>>,
}

/// Why a job failed or was cancelled
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    Plain(String),
    /// one of a job of an encrypted project that may quote its circuits or its user, encrypted
    Sealed(String),
}

/// A job of a device
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Job {
    pub job_id: String,
    pub device: String,
    pub calibration_date: String,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub estimated_duration: Option<f64>,
    #[serde(default)]
    pub timestamps: Option<Timestamps>,
    #[serde(default)]
    pub stage: Stage,
    #[serde(default)]
    pub status: JobStatus,
    #[serde(default)]
    pub failure_reason: Option<String>,
    #[serde(default)]
    pub cancellation_reason: Option<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub result: Option<JobResult>,
    /// of a job of an encrypted project, in place of its result
    #[serde(default)]
    pub sealed_result: Option<String>,
    /// of a job of an encrypted project, in place of the reason that it failed or was cancelled for, if
    /// that may quote its circuits or its user
    #[serde(default)]
    pub sealed_reason: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

impl From<&str> for Reason {
    /// A reason that quotes nobody
    fn from(reason: &str) -> Self {
        Self::Plain(reason.to_owned())
    }
}

impl Job {
    /// The seconds the job took to execute, once it has
    pub fn actual_duration(&self) -> Option<f64> {
        let execution = self.timestamps.as_ref()?.execution.as_ref()?;
        let start = IsoTime::parse(execution.started.as_ref()?)?;
        let finish = IsoTime::parse(execution.finished.as_ref()?)?;
        Some((finish.micros_since_epoch() - start.micros_since_epoch()) as f64 / 1e6)
    }
}

impl Serialize for Job {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let sealed = [
            ("sealed_result", &self.sealed_result),
            ("sealed_reason", &self.sealed_reason),
        ];
        let sealed = sealed.into_iter().filter(|(_, text)| text.is_some());
        let mut job = serializer.serialize_struct("Job", 15 + sealed.clone().count())?;
        job.serialize_field("job_id", &self.job_id)?;
        job.serialize_field("device", &self.device)?;
        job.serialize_field("calibration_date", &self.calibration_date)?;
        job.serialize_field("user_id", &self.user_id)?;
        job.serialize_field("estimated_duration", &self.estimated_duration)?;
        job.serialize_field("timestamps", &self.timestamps)?;
        job.serialize_field("stage", &self.stage)?;
        job.serialize_field("status", &self.status)?;
        job.serialize_field("failure_reason", &self.failure_reason)?;
        job.serialize_field("cancellation_reason", &self.cancellation_reason)?;
        job.serialize_field("download_url", &self.download_url)?;
        job.serialize_field("result", &self.result)?;
        for (name, text) in sealed {
            job.serialize_field(name, text)?;
        }
        job.serialize_field("created_at", &self.created_at)?;
        job.serialize_field("updated_at", &self.updated_at)?;
        job.serialize_field("actual_duration", &self.actual_duration())?;
        job.end()
    }
}

/// An ISO time, as pydantic writes the datetime Python reads from it
struct IsoTime {
    local: NaiveDateTime,
    offset: Option<FixedOffset>,
}

impl IsoTime {
    /// The time of an ISO text, with or without an offset
    fn parse(text: &str) -> Option<Self> {
        let text = text.replacen(' ', "T", 1);
        if let Ok(time) = DateTime::parse_from_rfc3339(&text) {
            return Some(Self {
                local: time.naive_local(),
                offset: Some(*time.offset()),
            });
        }
        let local = NaiveDateTime::parse_from_str(&text, "%Y-%m-%dT%H:%M:%S%.f").ok()?;
        Some(Self {
            local,
            offset: None,
        })
    }

    /// The time as pydantic writes it
    fn format(&self) -> String {
        let mut text = self.local.format("%Y-%m-%dT%H:%M:%S").to_string();
        let micros = self.local.nanosecond() / 1_000;
        if micros != 0 {
            text += &format!(".{micros:06}");
        }
        match self.offset {
            None => text,
            Some(offset) if offset.local_minus_utc() == 0 => text + "Z",
            Some(offset) => text + &offset.to_string(),
        }
    }

    /// Microseconds since 1970, a time without an offset being UTC's
    fn micros_since_epoch(&self) -> i64 {
        let offset = match self.offset {
            Some(offset) => offset.local_minus_utc(),
            None => 0,
        };
        self.local.and_utc().timestamp_micros() - i64::from(offset) * 1_000_000
    }
}

/// The time of the text, if there is one, which must be an ISO time
// generic over the error, as it must be the serializer's own
fn parse_iso_time<E: serde::ser::Error>(text: Option<&String>) -> Result<Option<IsoTime>, E> {
    let Some(text) = text else {
        return Ok(None);
    };
    match IsoTime::parse(text) {
        Some(time) => Ok(Some(time)),
        None => Err(E::custom(format!("Invalid isoformat string: '{text}'"))),
    }
}
