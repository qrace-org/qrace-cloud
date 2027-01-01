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

//! Recalibration with qrace-tuner, on the qrace-control executor's clusters or twin

mod calibration;
mod cancellation;
mod progress;
mod recipes;
mod results;
mod shots;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use qrace_control::qblox::HardwareConfig;
use qrace_control::spirack::SpiConfig;
use qrace_tuner::nodes::Graph;
use qrace_tuner::{
    DeviceConfig, DeviceState, ErrorKind, NodeConfig, Session, SessionConfig, read_spi_config,
};
use serde_json::{Map, Value};

use crate::libs::config::ConfigError;
use crate::libs::config::datetime::utc_now_str;
use crate::libs::config::device_parameters::{DeviceCalibration, RunnerConfig};

pub use calibration::get_calibration;
pub use cancellation::Cancellation;
pub use progress::{ElementKind, NodeProgress, NodeResults, NodeStatus, Update};
pub use qrace_tuner;
pub use recipes::check_recipes;
pub use results::{ElementResult, FoundValue, Line, Setting, Sweep};
pub use shots::{Shots, StateShots};

use progress::{note_progress, schedule_nodes};

/// The qubits' nodes, in order: tergite-tuner's of a recalibration
pub const QUBIT_NODES: [&str; 17] = [
    "resonator_spectroscopy",
    "qubit_01_spectroscopy",
    "rabi_oscillations",
    "ramsey_correction",
    "motzoi_parameter",
    "n_rabi_oscillations",
    "resonator_spectroscopy_1",
    "ro_frequency_two_state_optimization",
    "ro_amplitude_two_state_optimization",
    "qubit_12_spectroscopy",
    "rabi_oscillations_12",
    "ramsey_correction_12",
    "motzoi_12_parameter",
    "resonator_spectroscopy_2",
    "ro_frequency_three_state_optimization",
    "ro_amplitude_three_state_optimization",
    "three_state_discrimination",
];
/// The couplers' nodes, in order
pub const COUPLER_NODES: [&str; 4] = ["cz_chevron", "cz_calibration", "cz_local_phases", "cz_rb"];
/// What measures the qubits' gates, of which the runner keeps nothing: last, as the tuner
/// runs no coupler whose qubit fails a node before it
pub const BENCHMARKING_NODES: [&str; 1] = ["randomized_benchmarking"];

/// The configs a calibrator reads
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationFiles {
    /// The calibration seed, beside which the tuner's device state is kept
    pub seed_file: PathBuf,
    pub device_config: PathBuf,
    pub spi_config: PathBuf,
    pub node_config: PathBuf,
}

/// The executor's instruments, or its twin's, that a recalibration runs on
#[derive(Debug, Clone)]
// `'a`: it only borrows these from the executor, for the time of one recalibration
pub struct CalibrationHardware<'a> {
    /// The runner's config, with the calibration the device has now
    pub runner_config: &'a RunnerConfig,
    /// The hardware config the executor compiles for
    pub hardware_config: &'a HardwareConfig,
    /// Each cluster's address, by the name the hardware config gives it
    pub clusters: &'a BTreeMap<String, String>,
    /// The SPI rack's port, a serial port or socket://HOST:PORT, if there is a rack that
    /// sets the couplers' currents
    pub spi_port: Option<&'a str>,
    /// The executor's data folder
    pub data_dir: &'a Path,
    /// How long a cluster may take to answer, beyond how long its program plays; none for
    /// the tuner's own
    pub timeout: Option<Duration>,
}

/// Why a calibrator could not be made, or could not recalibrate
#[derive(Debug, thiserror::Error)]
pub enum CalibratorError {
    /// A config the calibrator reads is missing
    #[error("qrace-tuner's config {} not found", .0.display())]
    MissingConfig(PathBuf),
    /// What qrace-tuner refuses or fails at
    #[error(transparent)]
    Tuner(#[from] qrace_tuner::Error),
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// Stopped as its [`Cancellation`] asked
    #[error("the recalibration was cancelled")]
    Cancelled,
    /// A recipe asked of a device that no full recalibration has calibrated yet
    #[error("a recipe needs a full recalibration first: {} not found", .0.display())]
    NoFullRecalibration(PathBuf),
    #[error("{}: {error}", file.display())]
    Io {
        file: PathBuf,
        error: std::io::Error,
    },
    /// A tuner's value that is no calibration value
    #[error("{0}")]
    Invalid(String),
}

/// What a recalibration found: the device's new calibration, and the tuner's device state,
/// which the next starts from once [`TunerResults::save`] writes it
#[derive(Debug)]
pub struct Recalibrated {
    pub calibration: DeviceCalibration,
    pub results: TunerResults,
}

/// The tuner's device state of a recalibration, not yet written to its file
#[derive(Debug)]
pub struct TunerResults {
    file: PathBuf,
    state_json: String,
}

impl TunerResults {
    /// Writes the state to its file, for the next recalibration to start from
    pub fn save(&self) -> Result<(), CalibratorError> {
        std::fs::write(&self.file, &self.state_json).map_err(|error| CalibratorError::Io {
            file: self.file.clone(),
            error,
        })
    }
}

/// Recalibrates the device with qrace-tuner, from tergite-tuner's configs
#[derive(Debug, Clone)]
pub struct QraceTunerCalibrator {
    files: CalibrationFiles,
    device_config: DeviceConfig,
    node_config: NodeConfig,
    spi_config: Option<SpiConfig>,
}

impl QraceTunerCalibrator {
    /// Reads the configs once, each checked by qrace-tuner
    pub fn new(files: CalibrationFiles) -> Result<Self, CalibratorError> {
        for file in [&files.node_config, &files.device_config] {
            if !file.exists() {
                return Err(CalibratorError::MissingConfig(file.clone()));
            }
        }
        let device_config = DeviceConfig::read(&files.device_config)?;
        let node_config = NodeConfig::read(&files.node_config)?;
        let spi_config = if files.spi_config.is_file() {
            Some(read_spi_config(&files.spi_config)?)
        } else {
            None
        };
        Ok(Self {
            files,
            device_config,
            node_config,
            spi_config,
        })
    }

    /// Where the tuner's device state of the last recalibration is kept, beside the seed,
    /// which the next starts from
    pub fn results_file(&self) -> PathBuf {
        self.files.seed_file.with_extension("qrace-tuner.json")
    }

    /// Recalibrates the device, from the tuner's device state of the last recalibration,
    /// or from its device config the first time, which a recipe refuses
    ///
    /// It runs a recipe's nodes, or without one every node of a full recalibration. Its
    /// couplers are recalibrated where an SPI rack sets their currents; without one, they
    /// keep the calibration the device has. It blocks for as long as the nodes run, unless
    /// `cancellation` asks it to stop, which returns [`CalibratorError::Cancelled`]. None if
    /// the recipe has no node that can run on the device.
    ///
    /// `on_progress` is told how all its nodes go, before the first and as each starts and ends, and
    /// what each found.
    ///
    /// The tuner's device state is not written: the caller saves it if it keeps the result.
    pub fn recalibrate(
        &self,
        hardware: &CalibrationHardware<'_>,
        recipe_nodes: Option<&[String]>,
        cancellation: &Cancellation,
        on_progress: &mut dyn FnMut(Update),
    ) -> Result<Option<Recalibrated>, CalibratorError> {
        let runner_config = hardware.runner_config;
        let device = &runner_config.device_config;
        let couplers = self.couplers_to_tune(hardware);
        let nodes = nodes_to_run(recipe_nodes, !couplers.is_empty());
        if nodes.is_empty() {
            return Ok(None);
        }
        let results_file = self.results_file();
        let start = read_start_state(&results_file, recipe_nodes.is_some())?;
        tracing::info!("recalibrating {:?} and {couplers:?}...", device.qubit_ids);
        let state = self.run_nodes(
            hardware,
            &couplers,
            start,
            &nodes,
            cancellation,
            on_progress,
        )?;
        let results = TunerResults {
            file: results_file,
            state_json: to_compact_json(&state)?,
        };
        // a recipe without coupler nodes leaves the couplers' calibration as it was
        let tuned_couplers = if nodes.iter().any(|node| is_coupler_node(node)) {
            couplers.into_iter().collect()
        } else {
            BTreeSet::new()
        };
        self.finish_recalibration(&state, results, runner_config, &tuned_couplers)
            .map(Some)
    }

    /// The device's calibration of the state the nodes left, with the state to keep
    fn finish_recalibration(
        &self,
        state: &DeviceState,
        results: TunerResults,
        runner_config: &RunnerConfig,
        tuned_couplers: &BTreeSet<String>,
    ) -> Result<Recalibrated, CalibratorError> {
        let calibration = get_calibration(
            state,
            runner_config,
            &self.coupler_roles(),
            Some(tuned_couplers),
        );
        match calibration {
            Ok(calibration) => Ok(Recalibrated {
                calibration,
                results,
            }),
            // what was measured is kept for the next recalibration, though it gave no
            // calibration
            Err(error) => {
                results.save()?;
                Err(error)
            }
        }
    }

    /// The device's couplers, where an SPI rack and its config can set their currents
    fn couplers_to_tune(&self, hardware: &CalibrationHardware<'_>) -> Vec<String> {
        if hardware.spi_port.is_none() || self.spi_config.is_none() {
            return Vec::new();
        }
        let coupling_dict = &hardware.runner_config.device_config.coupling_dict;
        coupling_dict
            .values()
            .map(|(first, second)| format!("{first}_{second}"))
            .collect()
    }

    /// Runs the tuner's nodes from the starting state, and gets the state they leave
    fn run_nodes(
        &self,
        hardware: &CalibrationHardware<'_>,
        couplers: &[String],
        start: Option<DeviceState>,
        nodes: &[&str],
        cancellation: &Cancellation,
        on_progress: &mut dyn FnMut(Update),
    ) -> Result<DeviceState, CalibratorError> {
        let mut progress = schedule_nodes(nodes);
        on_progress(Update {
            nodes: progress.clone(),
            found: None,
        });
        let mut session = self.open_session(hardware, couplers, start)?;
        let stopper = session.get_stopper();
        cancellation.watch(move || stopper.stop());
        // the session does not remember a stop asked for before it runs
        if cancellation.is_requested() {
            return Err(CalibratorError::Cancelled);
        }
        let outcome = session.run_nodes_with(nodes, |change| {
            let found = note_progress(&mut progress, change);
            on_progress(Update {
                nodes: progress.clone(),
                found,
            });
        });
        let runs = match outcome {
            Ok(runs) => runs,
            Err(error) if error.kind == ErrorKind::Stopped && cancellation.is_requested() => {
                return Err(CalibratorError::Cancelled);
            }
            Err(error) => return Err(error.into()),
        };
        for (node, run) in runs {
            for (element, fits) in &run.fits {
                if let Err(failure) = fits {
                    tracing::warn!("{node}: {element} not calibrated: {failure}");
                }
            }
        }
        // the session, and so its hold on the instruments, is dropped on return
        Ok(session.get_state().clone())
    }

    /// Opens a tuner's session on the instruments, to start from the state given
    fn open_session(
        &self,
        hardware: &CalibrationHardware<'_>,
        couplers: &[String],
        start: Option<DeviceState>,
    ) -> Result<Session, CalibratorError> {
        // the SPI rack is opened only for couplers
        let (spi, spi_port) = if couplers.is_empty() {
            (None, None)
        } else {
            let port = hardware.spi_port.map(str::to_owned);
            (self.spi_config.clone(), port)
        };
        let output = hardware.data_dir.join("tuner").join(utc_now_str());
        Ok(Session::open(SessionConfig {
            qubits: hardware.runner_config.device_config.qubit_ids.clone(),
            couplers: couplers.to_vec(),
            spi,
            spi_port,
            device: self.device_config.clone(),
            nodes: self.node_config.clone(),
            hardware: hardware.hardware_config.clone(),
            clusters: hardware.clusters.clone(),
            start,
            output: Some(output),
            timeout: hardware.timeout.unwrap_or(SessionConfig::DEFAULT_TIMEOUT),
            depends_on: BTreeMap::new(),
        })?)
    }

    /// Each coupler's control and target qubits, by its name, as the device config gives
    /// them, those of couplers it gives none left out
    pub fn coupler_roles(&self) -> BTreeMap<String, (String, String)> {
        let mut roles = BTreeMap::new();
        for (name, coupler) in &self.device_config.couplers {
            let control = coupler.get("control_qubit").and_then(Value::as_str);
            let target = coupler.get("target_qubit").and_then(Value::as_str);
            if let (Some(control), Some(target)) = (control, target) {
                roles.insert(name.clone(), (control.to_owned(), target.to_owned()));
            }
        }
        roles
    }
}

/// The state as the Python binding's `to_json` writes it: compact, every table's keys
/// sorted
pub fn to_compact_json(state: &DeviceState) -> Result<String, CalibratorError> {
    let mut state = state.clone();
    for record in state
        .transmons
        .values_mut()
        .chain(state.couplers.values_mut())
    {
        *record = sort_table(std::mem::take(record));
    }
    serde_json::to_string(&state).map_err(|error| CalibratorError::Invalid(error.to_string()))
}

/// The nodes of a recalibration, in order: a recipe's, or every node of a full one. Coupler
/// nodes are left out where no couplers are tuned
fn nodes_to_run(recipe_nodes: Option<&[String]>, has_couplers: bool) -> Vec<&str> {
    let Some(recipe_nodes) = recipe_nodes else {
        return list_full_recalibration_nodes(has_couplers);
    };
    let mut nodes = Vec::new();
    for node in recipe_nodes {
        if is_coupler_node(node) && !has_couplers {
            tracing::warn!("skipping {node}: the device has no couplers to tune");
            continue;
        }
        nodes.push(node.as_str());
    }
    nodes
}

/// Every node of a full recalibration, in order
fn list_full_recalibration_nodes(has_couplers: bool) -> Vec<&'static str> {
    let mut nodes = QUBIT_NODES.to_vec();
    if has_couplers {
        nodes.extend(COUPLER_NODES);
    }
    nodes.extend(BENCHMARKING_NODES);
    nodes
}

/// The tuner's state of the last recalibration, to start from; none before the first, which
/// only a full recalibration may be
fn read_start_state(
    results_file: &Path,
    is_recipe: bool,
) -> Result<Option<DeviceState>, CalibratorError> {
    if results_file.exists() {
        return Ok(Some(DeviceState::read(results_file)?));
    }
    if is_recipe {
        // from the device config's first guesses, a recipe would save them over the
        // calibration for all it does not measure
        return Err(CalibratorError::NoFullRecalibration(
            results_file.to_path_buf(),
        ));
    }
    Ok(None)
}

/// Whether the tuner's node of the name calibrates couplers
fn is_coupler_node(name: &str) -> bool {
    // an unknown name is no coupler's: the tuner refuses it when run
    Graph::default()
        .get_node(name)
        .is_ok_and(|node| node.element.is_coupler())
}

/// The table with its keys, and those of the tables within, sorted
fn sort_table(table: Map<String, Value>) -> Map<String, Value> {
    let mut entries: Vec<_> = table.into_iter().collect();
    entries.sort_by(|first, second| first.0.cmp(&second.0));
    let mut sorted = Map::new();
    for (key, value) in entries {
        sorted.insert(key, sort_value(value));
    }
    sorted
}

/// The value with the keys of the tables within sorted
fn sort_value(value: Value) -> Value {
    match value {
        Value::Object(table) => Value::Object(sort_table(table)),
        Value::Array(items) => Value::Array(items.into_iter().map(sort_value).collect()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recipe_runs_its_nodes_in_its_order() {
        let recipe = ["t1", "cz_rb", "rabi_oscillations"].map(str::to_owned);

        let with_couplers = nodes_to_run(Some(&recipe), true);
        let without_couplers = nodes_to_run(Some(&recipe), false);

        assert_eq!(with_couplers, ["t1", "cz_rb", "rabi_oscillations"]);
        assert_eq!(without_couplers, ["t1", "rabi_oscillations"]);
    }

    #[test]
    fn a_recipe_of_coupler_nodes_alone_runs_nothing_without_couplers() {
        let recipe = ["cz_chevron".to_owned()];

        assert!(nodes_to_run(Some(&recipe), false).is_empty());
    }

    #[test]
    fn no_recipe_runs_every_node_of_a_full_recalibration() {
        assert_eq!(nodes_to_run(None, true).len(), 22);
        assert_eq!(nodes_to_run(None, false).len(), 18);
    }
}
