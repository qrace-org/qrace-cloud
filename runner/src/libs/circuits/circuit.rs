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

//! A gate-level job: the OpenQASM 3 circuits it uploads, and how each circuit's acquisitions
//! map to its classical bits

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A circuit of a gate-level job, written in OpenQASM 3. `num_clbits`, if given, must be the
/// number of classical bits its OpenQASM declares; if not, it is that number. The API checks
/// the job file; this only holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QasmCircuit {
    pub name: String,
    pub qasm: String,
    /// the text of each file the program includes, by the name it is included as
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub includes: BTreeMap<String, String>,
    #[serde(default)]
    pub num_clbits: Option<u64>,
    #[serde(default)]
    pub metadata: Map<String, Value>,
}

impl QasmCircuit {
    /// A circuit with no metadata
    pub fn new(name: impl Into<String>, qasm: impl Into<String>, num_clbits: Option<u64>) -> Self {
        Self {
            name: name.into(),
            qasm: qasm.into(),
            includes: BTreeMap::new(),
            num_clbits,
            metadata: Map::new(),
        }
    }
}

/// The meas_level of a job whose readouts are recorded as traces, not integrated
pub(crate) const RAW_MEAS_LEVEL: i64 = 0;

/// The params of a gate-level job: its circuits and how to measure them
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CircuitJobParams {
    pub circuits: Vec<QasmCircuit>,
    pub shots: u64,
    #[serde(default = "get_default_meas_level")]
    pub meas_level: i64,
    #[serde(default = "get_default_meas_return")]
    pub meas_return: String,
}

/// A qubit measured into a classical bit
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measurement {
    /// the number in the qubit's id, e.g. 12 of q12, which keys its discriminator
    pub qubit_id: i64,
    /// the index of the classical bit it is measured into
    pub clbit: u64,
}

impl Serialize for Measurement {
    /// As `[qubit_id, clbit]`
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (self.qubit_id, self.clbit).serialize(serializer)
    }
}

// `'de` is serde's: the lifetime of the input being read, which nothing here borrows
impl<'de> Deserialize<'de> for Measurement {
    /// From `[qubit_id, clbit]`
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (qubit_id, clbit) = Deserialize::deserialize(deserializer)?;
        Ok(Self { qubit_id, clbit })
    }
}

/// Where a circuit's acquisitions go: the i-th measurement is acquired on channel i
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CircuitReadout {
    pub name: String,
    pub num_clbits: u64,
    /// in the order they are made
    pub measurements: Vec<Measurement>,
}

/// A circuit compiled to an executor's program
#[derive(Debug, Clone)]
pub struct CircuitExperiment<T> {
    /// unique in its job
    pub name: String,
    pub schedule: T,
    /// the seconds it takes to run all its shots
    pub duration: f64,
    pub readout: CircuitReadout,
}

/// What is left of a circuit's name: its letters and numbers, spaces and `-_,.()`, then `~`
/// and its place in the job
pub fn get_experiment_name(circuit_name: &str, index: usize) -> String {
    static KEPT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[^\p{L}\p{N} \-_,.()]").expect("a valid pattern"));
    format!("{}~{index}", KEPT.replace_all(circuit_name, ""))
}

/// The meas_level of a job that gives none: discriminated
fn get_default_meas_level() -> i64 {
    2
}

/// The meas_return of a job that gives none: every shot
fn get_default_meas_return() -> String {
    "single".to_owned()
}
