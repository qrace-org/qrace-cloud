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

//! The executor: a device's instruments, or their twin, and what its circuits are compiled
//! with

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use num_complex::Complex64;
use qrace_control::qblox::{
    AcquisitionResult, AcquisitionValues, Cluster, ClusterInstructions, RunControl,
};
use qrace_control::spirack::{ModuleType as SpiModuleType, SpiRack};
use qrace_control::{Error, ErrorKind};
use qrace_twin::{BiasLine, Emulators, Options, Twin};

use crate::libs::calibrator::{
    CalibrationFiles, CalibrationHardware, Cancellation, QraceTunerCalibrator, TunerResults, Update,
};
use crate::libs::circuits::{CircuitExperiment, CompiledProgram, Compiler, QasmCircuit};
use crate::libs::config::device_parameters::{
    DeviceCalibration, RunnerConfig, save_calibration_seed,
};
use crate::libs::config::hardware::load_hardware_config;
use crate::libs::config::instruments::{InstrumentConfig, Instruments};
use crate::libs::config::{Calibrator, DeviceSettings};
use crate::libs::executor::twin::{get_chip, get_modules, get_wiring, read_biases};
use crate::libs::executor::{ExecutorError, ExperimentLogger};
use crate::libs::results::{Acquisitions, Dataset, MeasLevel, MeasReturn, NativeConfig};

/// The port of a cluster's SCPI server, where its address gives none
const SCPI_PORT: u16 = 5025;
/// How long the twin's SPI rack may take to answer
const RACK_TIMEOUT: Duration = Duration::from_secs(1);
const CLUSTER_INSTRUMENT_TYPE: &str = "Cluster";
const SPI_RACK_INSTRUMENT_TYPE: &str = "SPI-Rack";

/// How long the instruments may take
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// for a cluster to answer, and to finish beyond what its program plays
    pub cluster: Duration,
    /// the same of the twin of a simulated chip, which answers once it has played the chip
    pub twin: Duration,
    /// for the twin to answer the calibrator, beyond how long a program plays: it
    /// simulates each shot, which takes far longer than the shot
    pub tuner_twin: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            cluster: Duration::from_secs(10),
            twin: Duration::from_secs(300),
            tuner_twin: Duration::from_secs(1800),
        }
    }
}

/// What an executor is made of
#[derive(Debug, Clone)]
pub struct ExecutorOptions {
    /// the clusters' Qblox hardware compilation config, which qrace-control reads
    pub hardware_config_file: PathBuf,
    /// the instruments: the clusters' addresses and modules
    pub instruments_file: PathBuf,
    /// the device's runner config, with its calibration
    pub runner_config: RunnerConfig,
    /// where each experiment's folder and log go
    pub data_dir: PathBuf,
    /// what the calibrator reads, and the seed that a recalibration writes to
    pub calibration: CalibrationFiles,
    /// what the device recalibrates with; none never recalibrates it
    pub calibrator: Calibrator,
    pub timeouts: Timeouts,
}

impl ExecutorOptions {
    /// The options of the device of the settings, its runner config read with its seed
    pub fn from_settings(settings: &DeviceSettings) -> Result<Self, ExecutorError> {
        Ok(Self {
            hardware_config_file: settings.hardware_config_file.clone(),
            instruments_file: settings.instruments_file.clone(),
            runner_config: RunnerConfig::from_toml(&settings.config, &settings.calibration_seed)?,
            data_dir: settings.executor_data_dir(),
            calibration: CalibrationFiles {
                seed_file: settings.calibration_seed.clone(),
                device_config: settings.calibration_device_config_file.clone(),
                spi_config: settings.calibration_spi_config_file.clone(),
                node_config: settings.calibration_node_config_file.clone(),
            },
            calibrator: settings.calibrator,
            timeouts: Timeouts::default(),
        })
    }
}

/// Runs a device's circuits with qrace-control: on its clusters, or on qrace-control's twin of the
/// chip of its runner config's simulator section
pub struct QraceControlExecutor {
    // holds the runner config behind an `Arc`, so that those who ask for it share one copy
    compiler: Compiler,
    data_dir: PathBuf,
    seed_file: PathBuf,
    calibrator: Option<QraceTunerCalibrator>,
    /// the tuner's results of a recalibration whose calibration is yet to be kept
    unsaved_results: Option<TunerResults>,
    timeouts: Timeouts,
    experiment_delay: Duration,
    /// each cluster's address, by its name
    addresses: BTreeMap<String, String>,
    spi_port: Option<String>,
    biases: BTreeMap<String, BiasLine>,
    twin: Option<Emulators>,
}

impl QraceControlExecutor {
    /// Reads the device's files and, for a simulated chip, starts its twin
    pub fn new(options: ExecutorOptions) -> Result<Self, ExecutorError> {
        let calibrator = create_calibrator(&options)?;
        let hardware_config = load_hardware_config(&options.hardware_config_file)?;
        // `Arc`: the compiler, its threads and the callers share the one config
        let config = Arc::new(options.runner_config);
        let compiler = Compiler::new(config.clone(), hardware_config)?;
        let instruments = Instruments::from_yaml(&options.instruments_file)?;
        let clusters = list_clusters(&instruments);
        let rack = find_rack(&instruments);

        let (twin, biases) =
            start_twin(&compiler, &clusters, rack, &options.calibration.spi_config)?;
        let mut executor = Self {
            data_dir: options.data_dir,
            seed_file: options.calibration.seed_file,
            calibrator,
            unsaved_results: None,
            timeouts: options.timeouts,
            experiment_delay: get_experiment_delay(&instruments)?,
            addresses: BTreeMap::new(),
            spi_port: None,
            biases,
            twin,
            compiler,
        };
        executor.set_parking_currents(rack.map(|(name, _)| name))?;
        executor.set_addresses(&clusters, rack);
        Ok(executor)
    }

    /// The device's runner config, with its calibration
    pub fn runner_config(&self) -> &Arc<RunnerConfig> {
        self.compiler.runner_config()
    }

    /// What the circuits are compiled with
    pub fn compiler(&self) -> &Compiler {
        &self.compiler
    }

    /// Where each experiment's folder and log go
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Each cluster's address, by its name
    pub fn cluster_addresses(&self) -> &BTreeMap<String, String> {
        &self.addresses
    }

    /// The port of the SPI rack that sets the couplers' currents, if there is one
    pub fn spi_port(&self) -> Option<&str> {
        self.spi_port.as_deref()
    }

    /// Whether the circuits run on the twin of a simulated chip
    pub fn is_simulated(&self) -> bool {
        self.twin.is_some()
    }

    /// The SPI rack's DAC of each coupler that the twin biases
    pub fn biases(&self) -> &BTreeMap<String, BiasLine> {
        &self.biases
    }

    /// Compiles the circuits of a gate-level job for the clusters
    ///
    /// This needs the stack of a [`CircuitPool`](crate::libs::circuits::CircuitPool) thread.
    pub fn to_circuit_experiments(
        &self,
        circuits: &[QasmCircuit],
        native_config: &NativeConfig,
    ) -> Result<Vec<CircuitExperiment<CompiledProgram>>, ExecutorError> {
        Ok(self.compiler.to_circuit_experiments(
            circuits,
            native_config.shots,
            native_config.meas_level.into(),
        )?)
    }

    /// Runs a circuit's program on the clusters, and gets the IQ point of each shot of each
    /// acquisition channel, or their mean, or the trace of each. A cancellation stops the clusters
    pub fn run_native(
        &self,
        experiment: &CircuitExperiment<CompiledProgram>,
        native_config: &NativeConfig,
        logger: &ExperimentLogger,
        cancellation: &Cancellation,
    ) -> Result<Dataset, ExecutorError> {
        if !self.experiment_delay.is_zero() {
            std::thread::sleep(self.experiment_delay);
        }
        let compiled = &experiment.schedule;
        logger.info(&format!(
            "Program of {}:\n{}",
            experiment.name, compiled.qasm
        ));
        let answer_timeout = if self.twin.is_none() {
            self.timeouts.cluster
        } else {
            self.timeouts.twin
        };
        let timeout = get_run_timeout(experiment.duration, answer_timeout)?;
        let mut results = BTreeMap::new();
        for instructions in &compiled.runs {
            results.extend(self.run_on_clusters(
                instructions,
                answer_timeout,
                timeout,
                cancellation,
            )?);
        }
        get_dataset(results, compiled, native_config)
    }

    /// Adds to the calibration the frames the device's pulse-level jobs may play on and its
    /// gates' defcals, where its runner config sets pulse limits
    pub fn add_pulse_calibration(
        &self,
        calibration: DeviceCalibration,
    ) -> Result<DeviceCalibration, ExecutorError> {
        Ok(self.compiler.add_pulse_calibration(calibration)?)
    }

    /// Recalibrates the device with its calibrator, on its clusters or twin: a recipe's
    /// nodes, or every node without one. None if the device has no calibrator, or the recipe
    /// has no node that can run on it. `on_progress` is told how the nodes go as it runs.
    ///
    /// Nothing is kept until [`QraceControlExecutor::keep_calibration`], so that a
    /// recalibration cancelled meanwhile leaves no trace.
    pub fn recalibrate(
        &mut self,
        recipe_nodes: Option<&[String]>,
        cancellation: &Cancellation,
        on_progress: &mut dyn FnMut(Update),
    ) -> Result<Option<DeviceCalibration>, ExecutorError> {
        self.unsaved_results = None;
        let Some(calibrator) = &self.calibrator else {
            return Ok(None);
        };
        let hardware = CalibrationHardware {
            runner_config: self.compiler.runner_config(),
            hardware_config: self.compiler.hardware(),
            clusters: &self.addresses,
            spi_port: self.spi_port.as_deref(),
            data_dir: &self.data_dir,
            timeout: self.twin.is_some().then_some(self.timeouts.tuner_twin),
        };
        let found = calibrator.recalibrate(&hardware, recipe_nodes, cancellation, on_progress)?;
        let Some(recalibrated) = found else {
            return Ok(None);
        };
        self.unsaved_results = Some(recalibrated.results);
        Ok(Some(recalibrated.calibration))
    }

    /// Keeps a new calibration in the seed file, and the tuner's results it came from, and
    /// runs the jobs after it on it
    pub fn keep_calibration(
        &mut self,
        calibration: &DeviceCalibration,
    ) -> Result<(), ExecutorError> {
        if let Some(results) = self.unsaved_results.take() {
            results.save()?;
        }
        tracing::info!(
            "calibration complete. Saving to {}...",
            self.seed_file.display()
        );
        save_calibration_seed(calibration, &self.seed_file)?;
        // so that the jobs after it run on it, not on the calibration it began with
        let mut config = RunnerConfig::clone(self.compiler.runner_config());
        config.calibration_config = Some(calibration.to_calibration_config()?);
        self.compiler = self.compiler.recalibrated(Arc::new(config))?;
        Ok(())
    }

    /// Stops the twin of a simulated chip
    pub fn close(&mut self) {
        self.twin = None;
    }

    /// Sets each coupler the twin biases to the parking current of its calibration, as a
    /// real rack keeps it from the recalibration before; the twin's starts at 0 A
    fn set_parking_currents(&self, rack: Option<&str>) -> Result<(), ExecutorError> {
        let (Some(twin), Some(rack)) = (&self.twin, rack) else {
            return Ok(());
        };
        let config = self.compiler.runner_config();
        if self.biases.is_empty() || config.calibration_config.is_none() {
            return Ok(());
        }
        let currents = collect_parking_currents(DeviceCalibration::from_config(config)?);
        let mut biases = Vec::new();
        for (name, bias) in &self.biases {
            if let Some(&current) = currents.get(name)
                && current != 0.0
            {
                biases.push((bias, current));
            }
        }
        if biases.is_empty() {
            return Ok(());
        }
        let (_, racks) = twin.get_addresses();
        let address = racks
            .get(rack)
            .ok_or_else(|| ExecutorError::Refused(format!("the twin has no SPI rack {rack}")))?;
        set_currents(address, &biases)?;
        tracing::info!("parked the twin's couplers at {currents:?}");
        Ok(())
    }

    /// Keeps where the clusters and the SPI rack are reached: at the twin, or as the
    /// instruments file gives them
    fn set_addresses(
        &mut self,
        clusters: &[(&str, &InstrumentConfig)],
        rack: Option<(&str, &InstrumentConfig)>,
    ) {
        match &self.twin {
            Some(twin) => {
                let (address, racks) = twin.get_addresses();
                for (name, _) in clusters {
                    self.addresses.insert((*name).to_owned(), address.clone());
                }
                if let Some((name, _)) = rack {
                    self.spi_port = racks.get(name).cloned();
                }
            }
            None => {
                for (name, conf) in clusters {
                    self.addresses.insert((*name).to_owned(), get_address(conf));
                }
                if let Some((_, conf)) = rack
                    && !is_dummy(conf)
                {
                    self.spi_port = conf.port.clone();
                }
            }
        }
    }

    /// Runs the instructions on their clusters, and gets what each acquisition measured
    fn run_on_clusters(
        &self,
        cluster_instructions: &BTreeMap<String, ClusterInstructions>,
        answer_timeout: Duration,
        timeout: Duration,
        cancellation: &Cancellation,
    ) -> Result<BTreeMap<String, AcquisitionResult>, ExecutorError> {
        let mut clusters = Vec::with_capacity(cluster_instructions.len());
        for (name, instructions) in cluster_instructions {
            let address = self.addresses.get(name).ok_or_else(|| {
                ExecutorError::Refused(format!("the instruments file lists no cluster {name}"))
            })?;
            clusters.push((Cluster::connect(address, answer_timeout)?, instructions));
        }
        // every cluster is ready before the first is started
        for (cluster, instructions) in &mut clusters {
            cluster.prepare(instructions)?;
        }
        let results = play(&mut clusters, timeout, cancellation);
        if results.is_err() {
            // one that failed, or was stopped, leaves the others playing
            for (cluster, _) in &mut clusters {
                if let Err(error) = cluster.stop_all_sequencers() {
                    tracing::warn!("a cluster may still play: {error}");
                }
            }
        }
        results
    }
}

/// Starts the clusters, waits until they have played their instructions, and gets what each acquisition
/// measured. A cancellation stops them
fn play(
    clusters: &mut [(Cluster, &ClusterInstructions)],
    timeout: Duration,
    cancellation: &Cancellation,
) -> Result<BTreeMap<String, AcquisitionResult>, ExecutorError> {
    let mut controls = Vec::with_capacity(clusters.len());
    for (cluster, instructions) in clusters.iter_mut() {
        cluster.start(instructions)?;
        controls.push(cluster.get_run_control());
    }
    cancellation.watch(move || controls.iter().for_each(RunControl::stop));

    let mut results = BTreeMap::new();
    for (cluster, instructions) in clusters {
        cluster.wait_done(instructions, timeout)?;
        results.extend(cluster.get_results(instructions)?);
    }
    Ok(results)
}

/// The calibrator the device is recalibrated with, if any
fn create_calibrator(
    options: &ExecutorOptions,
) -> Result<Option<QraceTunerCalibrator>, ExecutorError> {
    Ok(match options.calibrator {
        Calibrator::QraceTuner => Some(QraceTunerCalibrator::new(options.calibration.clone())?),
        Calibrator::None => None,
    })
}

/// The instruments file's clusters, with their names
fn list_clusters(instruments: &Instruments) -> Vec<(&str, &InstrumentConfig)> {
    let mut clusters = Vec::new();
    for (name, conf) in &instruments.0 {
        if conf.instrument_type == CLUSTER_INSTRUMENT_TYPE {
            clusters.push((name.as_str(), conf));
        }
    }
    clusters
}

/// The instruments file's SPI rack, if it lists one
fn find_rack(instruments: &Instruments) -> Option<(&str, &InstrumentConfig)> {
    for (name, conf) in &instruments.0 {
        if conf.instrument_type == SPI_RACK_INSTRUMENT_TYPE {
            return Some((name.as_str(), conf));
        }
    }
    None
}

/// Starts the twin of the simulated chip of the runner config's simulator section, behind
/// the instruments' one dummy cluster; none for a device on clusters
fn start_twin(
    compiler: &Compiler,
    clusters: &[(&str, &InstrumentConfig)],
    rack: Option<(&str, &InstrumentConfig)>,
    spi_config: &Path,
) -> Result<(Option<Emulators>, BTreeMap<String, BiasLine>), ExecutorError> {
    let Some(simulator) = &compiler.runner_config().simulator else {
        refuse_dummy_clusters(clusters)?;
        return Ok((None, BTreeMap::new()));
    };
    refuse_real_instruments(clusters, rack)?;
    let [(name, conf)] = clusters else {
        return Err(ExecutorError::Refused(format!(
            "a simulated chip plays behind one cluster, but the instruments file lists {}",
            clusters.len()
        )));
    };
    let biases = match rack {
        Some((rack, _)) if spi_config.is_file() => read_biases(spi_config, rack)?,
        _ => BTreeMap::new(),
    };
    let chip = get_chip(&simulator.chip, compiler.hardware_document())?;
    let wiring = get_wiring(&simulator.chip, compiler.hardware_document(), name, &biases)?;
    let options = Options {
        cluster: (*name).to_owned(),
        modules: match &conf.modules {
            Some(modules) => get_modules(modules)?,
            None => BTreeMap::new(),
        },
        ..Options::default()
    };
    let twin = Twin::start_with_options(chip, wiring, &options).map_err(|error| {
        let kind = if error.is_listening() {
            ErrorKind::Connection
        } else {
            ErrorKind::InvalidInput
        };
        Error::new(kind, error.to_string())
    })?;
    Ok((Some(twin), biases))
}

/// Refuses a dummy cluster on a device without a simulated chip for it to play on
fn refuse_dummy_clusters(clusters: &[(&str, &InstrumentConfig)]) -> Result<(), ExecutorError> {
    let mut dummies = Vec::new();
    for (name, conf) in clusters {
        if is_dummy(conf) {
            dummies.push(*name);
        }
    }
    if dummies.is_empty() {
        return Ok(());
    }
    Err(ExecutorError::Refused(format!(
        "{} is a dummy cluster, which plays on a simulated chip: add a \
         [simulator.chip] section to the runner config, or set is_dummy to false for \
         a real cluster",
        dummies.join(", ")
    )))
}

/// Refuses a real instrument on a device with a simulated chip
fn refuse_real_instruments(
    clusters: &[(&str, &InstrumentConfig)],
    rack: Option<(&str, &InstrumentConfig)>,
) -> Result<(), ExecutorError> {
    let mut real = Vec::new();
    for (name, conf) in clusters.iter().copied().chain(rack) {
        if !is_dummy(conf) {
            real.push(name);
        }
    }
    if real.is_empty() {
        return Ok(());
    }
    Err(ExecutorError::Refused(format!(
        "a simulated chip plays behind dummy instruments, but {} is not one",
        real.join(", ")
    )))
}

/// Whether the instruments file calls the instrument a dummy
fn is_dummy(conf: &InstrumentConfig) -> bool {
    conf.is_dummy.unwrap_or(false)
}

/// How long to wait before each experiment
fn get_experiment_delay(instruments: &Instruments) -> Result<Duration, ExecutorError> {
    Duration::try_from_secs_f64(instruments.experiment_delay().max(0.0))
        .map_err(|error| ExecutorError::Refused(format!("experiment_delay: {error}")))
}

/// Each coupler's parking current in the calibration, by its name
fn collect_parking_currents(calibration: DeviceCalibration) -> BTreeMap<String, f64> {
    let mut currents = BTreeMap::new();
    for coupler in calibration.couplers.into_iter().flatten() {
        if let (Some(name), Some(bias)) = (coupler.full_name, coupler.cz_pulse_dc_bias) {
            currents.insert(name, bias.value);
        }
    }
    currents
}

/// Sets the currents of the SPI rack's DACs
fn set_currents(address: &str, biases: &[(&BiasLine, f64)]) -> Result<(), ExecutorError> {
    let mut rack = SpiRack::connect(address, RACK_TIMEOUT)?;
    let modules: BTreeSet<u8> = biases.iter().map(|(bias, _)| bias.module).collect();
    for module in modules {
        rack.add_spi_module(module, SpiModuleType::S4g)?;
    }
    for &(bias, current) in biases {
        rack.set_current(bias.module, bias.dac, current)?;
    }
    Ok(())
}

/// A real cluster's address
fn get_address(conf: &InstrumentConfig) -> String {
    let address = conf.ip_address.as_deref().unwrap_or("None");
    if address.contains(':') {
        address.to_owned()
    } else {
        format!("{address}:{SCPI_PORT}")
    }
}

/// How long a program that plays for the duration may take, the answer included
fn get_run_timeout(seconds: f64, answer_timeout: Duration) -> Result<Duration, ExecutorError> {
    if let Ok(duration) = Duration::try_from_secs_f64(seconds.max(0.0))
        && let Some(timeout) = duration.checked_add(answer_timeout)
    {
        return Ok(timeout);
    }
    let message = format!("{seconds} s is no time to wait");
    Err(Error::new(ErrorKind::InvalidInput, message).into())
}

/// The dataset of a run's results, per acquisition channel its IQ point of each shot, or
/// their mean
fn get_dataset(
    mut results: BTreeMap<String, AcquisitionResult>,
    compiled: &CompiledProgram,
    native_config: &NativeConfig,
) -> Result<Dataset, ExecutorError> {
    let mut dataset = Dataset::new();
    for ((label, &start), channel) in compiled.labels.iter().zip(&compiled.starts).zip(0..) {
        let result = results.remove(label).ok_or_else(|| {
            ExecutorError::Refused(format!("the clusters kept no results of {label}"))
        })?;
        let values = match result.values {
            AcquisitionValues::Iq(values) => values,
            AcquisitionValues::Thresholded(values)
            | AcquisitionValues::Counts(values)
            | AcquisitionValues::Times(values) => values
                .into_iter()
                .map(|value| Complex64::new(value, 0.0))
                .collect(),
            _ => {
                return Err(ExecutorError::Refused(format!(
                    "the results of {label} are not IQ points"
                )));
            }
        };
        let acquisitions = match (native_config.meas_level, native_config.meas_return) {
            (MeasLevel::Raw, _) => Acquisitions::Trace {
                values,
                frequency: find_frequency(compiled, label),
                start,
            },
            (_, MeasReturn::Averaged) => Acquisitions::from_mean_of(&values),
            (_, MeasReturn::Appended) => Acquisitions::PerShot(values),
        };
        dataset.insert(channel, acquisitions);
    }
    Ok(dataset)
}

/// The frequency that a trace is still at: that of the oscillator which the sequencer that
/// acquired the label would have mixed it down with, 0 Hz where it has none
fn find_frequency(compiled: &CompiledProgram, label: &str) -> f64 {
    let sequencers = compiled
        .runs
        .iter()
        .flat_map(BTreeMap::values)
        .flat_map(|cluster| cluster.modules.values())
        .flat_map(|module| module.sequencers.values());
    for sequencer in sequencers {
        let mut acquisitions = sequencer.acq_hardware_mapping.iter();
        if acquisitions.any(|acquisition| acquisition.acq_label == label) {
            return sequencer.settings.modulation_freq.unwrap_or(0.0);
        }
    }
    0.0
}
