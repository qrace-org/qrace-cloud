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

//! The files of a digital twin, made of those of the real device: the same configs, with a simulated chip
//! that has the values which the device's calibration knows

use std::fmt::Write;
use std::path::Path;

use serde_json::Value;
use serde_yaml_ng::Value as Yaml;

use crate::libs::circuits::{self, Qubit, SAMPLE_TIME, get_drag_samples, get_element_name};
use crate::libs::config::DeviceSettings;
use crate::libs::config::device_parameters::{
    CalibrationValue, DeviceCalibration, PhaseDirection, RunnerConfig,
};
use crate::libs::config::hardware::load_hardware_config;
use crate::libs::config::instruments::Instruments;

const EXAMPLE: &str = "  # an example: no calibration has measured it";
/// What stands in for a value that the calibration may have, but has not
const ANHARMONICITY: f64 = -0.2e9;
const DECOHERENCE_TIME: f64 = 5e-5;
/// Examples for what no calibration measures
const DISPERSIVE_SHIFT: f64 = -0.5e6;
/// how far the resonator's dip moves at a readout that is too strong
const BARE_SHIFT: f64 = -2e6;
/// how much stronger than the calibrated readout one is that moves the dip half way there
const CRITICAL_RATIO: f64 = 5.0;
const CHIP_HEADER: &str = "
# The chip that is simulated. Its frequencies, pulses and times are those of the real one's calibration. What is
# marked as an example is not: put in what you know of the chip.
# See https://qrace-org.github.io/qrace-cloud/latest/runner/configuration.html#simulated-devices
[simulator.chip]
# the noise of a shot's I, and of its Q, over a microsecond, in full-scale units of the readout's input
readout_noise = 0.0067  # an example: no calibration has measured it
";
const COUPLER_VALUES: &str = "\
# examples: no calibration has measured them
max_frequency = 7.5e9
anharmonicity = -0.15e9
flux_offset = 0.25
flux_per_current = 100.0
flux_per_amplitude = 0.1
";

/// Writes the files of a twin of a device to a folder, under the names that an instance gives them.
/// What the device has none of is left out.
///
/// # Errors
///
/// Refuses a device that is simulated itself, is not calibrated, or has not one cluster.
pub fn write_files(name: &str, real: &DeviceSettings, folder: &Path) -> Result<(), String> {
    let config =
        RunnerConfig::from_toml(&real.config, &real.calibration_seed).map_err(to_message)?;
    if config.general_config.simulator {
        return Err(format!("{} is simulated itself", config.name));
    }
    let hardware = load_hardware_config(&real.hardware_config_file).map_err(to_message)?;
    let guesses = read_toml(&real.calibration_device_config_file).unwrap_or_default();
    let chip = describe_chip(&config, &hardware, &guesses)?;

    let config = describe_config(name, &config.name, &real.config)? + &chip;
    write(&folder.join("runner_config.toml"), &config)?;
    let instruments = describe_instruments(&real.instruments_file, &hardware)?;
    write(&folder.join("instruments.yml"), &instruments)?;
    for (file, name) in [
        (&real.calibration_seed, "calibration.seed.toml"),
        (&real.hardware_config_file, "hardware-config.json"),
        (
            &real.calibration_device_config_file,
            "device_config.calib.toml",
        ),
        (&real.calibration_node_config_file, "node_config.calib.toml"),
        (&real.calibration_spi_config_file, "spi_config.calib.toml"),
    ] {
        if file.is_file() {
            let copied = std::fs::copy(file, folder.join(name));
            copied.map_err(|error| describe_failure(file, error))?;
        }
    }
    Ok(())
}

/// The real device's runner config as that of its twin, without the chip
fn describe_config(name: &str, real_name: &str, file: &Path) -> Result<String, String> {
    let mut config = read_toml(file)?;
    config.remove("simulator");
    let general = config.get_mut("general_config");
    let general = general.and_then(toml::Value::as_table_mut);
    let general = general.ok_or_else(|| format!("{}: no general_config", file.display()))?;
    general.insert("name".to_owned(), name.into());
    general.insert("twin_of".to_owned(), real_name.into());
    general.insert("simulator".to_owned(), true.into());
    let description = format!("The digital twin of {real_name}");
    general.insert("description".to_owned(), description.into());
    toml::to_string(&config).map_err(to_message)
}

/// The real device's instruments as dummies, its cluster with the modules that the twin plays
fn describe_instruments(file: &Path, hardware: &Value) -> Result<String, String> {
    let instruments = Instruments::from_yaml(file).map_err(to_message)?;
    let clusters = instruments.0.values();
    let count = clusters
        .filter(|instrument| instrument.instrument_type == "Cluster")
        .count();
    if count != 1 {
        return Err(format!(
            "a twin plays one cluster, but {} lists {count}",
            file.display()
        ));
    }
    let text = std::fs::read_to_string(file).map_err(|error| describe_failure(file, error))?;
    let mut document: Yaml = serde_yaml_ng::from_str(&text).map_err(to_message)?;
    for (name, instrument) in document.as_mapping_mut().into_iter().flatten() {
        let Some(fields) = instrument.as_mapping_mut() else {
            continue;
        };
        fields.insert("is_dummy".into(), true.into());
        fields.remove("experiment_delay");
        if fields.get("instrument_type").and_then(Yaml::as_str) != Some("Cluster") {
            continue;
        }
        // one for documentation, as nothing may reach the real cluster
        fields.insert("ip_address".into(), "192.0.2.1".into());
        let modules = name
            .as_str()
            .and_then(|name| hardware["hardware_description"][name].get("modules"));
        if !fields.contains_key("modules")
            && let Some(modules) = modules
        {
            let modules = serde_yaml_ng::to_value(modules).map_err(to_message)?;
            fields.insert("modules".into(), modules);
        }
    }
    serde_yaml_ng::to_string(&document).map_err(to_message)
}

/// The section of the runner config with the simulated chip
fn describe_chip(
    config: &RunnerConfig,
    hardware: &Value,
    guesses: &toml::Table,
) -> Result<String, String> {
    let calibration = DeviceCalibration::from_config(config).map_err(to_message)?;
    let pulses = circuits::get_device(config).map_err(to_message)?;
    let mut text = CHIP_HEADER.to_owned();
    for name in &config.device_config.qubit_ids {
        let found = calibration
            .qubits
            .iter()
            .find(|qubit| qubit.name.as_ref() == Some(name));
        let qubit = found.and_then(|qubit| Some((qubit, pulses.qubits.get(&qubit.id?)?)));
        let (values, pulses) = qubit.ok_or_else(|| describe_gap(name, "calibration"))?;
        let chip_qubit = ChipQubit {
            name: &pulses.name,
            pulses,
            anharmonicity: get_known(values.anharmonicity.as_ref()),
            guessed_anharmonicity: read_anharmonicity(guesses, &pulses.name)
                .unwrap_or(ANHARMONICITY),
            t1: get_known(values.t1_decoherence.as_ref()),
            t2: get_known(values.t2_decoherence.as_ref()),
            direction: config.device_config.phase_directions.get(name).copied(),
        };
        text += &chip_qubit.describe(hardware)?;
    }
    for (first, second) in config.device_config.coupling_dict.values() {
        text += &describe_coupler(first, second, hardware);
    }
    Ok(text)
}

/// What is known of a transmon and its resonator
struct ChipQubit<'c> {
    /// as in the hardware config
    name: &'c str,
    pulses: &'c Qubit,
    anharmonicity: Option<f64>,
    guessed_anharmonicity: f64,
    t1: Option<f64>,
    t2: Option<f64>,
    direction: Option<PhaseDirection>,
}

impl ChipQubit<'_> {
    /// The sections of the transmon and of its resonator
    fn describe(&self, hardware: &Value) -> Result<String, String> {
        let name = self.name;
        let missing = |what| describe_gap(name, what);
        let frequency = self.pulses.frequency.filter(|value| *value > 0.0);
        let frequency = frequency.ok_or_else(|| missing("frequency"))?;
        let samples = get_drag_samples(self.pulses).map_err(to_message)?;
        let area: f64 = samples.iter().map(|sample| sample.re * SAMPLE_TIME).sum();
        if area == 0.0 {
            return Err(missing("pi pulse"));
        }
        // the pi pulse is half a turn, and reaches the chip through its output's attenuation
        let rabi_frequency = 0.5 / (area.abs() * get_gain(hardware, name, "mw", "01"));
        let t1 = self.t1.unwrap_or(DECOHERENCE_TIME);
        let t2 = self.t2.unwrap_or(DECOHERENCE_TIME).min(2.0 * t1);

        let mut text = format!("\n[simulator.chip.qubits.{name}]\n");
        add(&mut text, "frequency", frequency, true);
        let anharmonicity = self.anharmonicity.unwrap_or(self.guessed_anharmonicity);
        let is_known = self.anharmonicity.is_some();
        add(&mut text, "anharmonicity", anharmonicity, is_known);
        add(&mut text, "rabi_frequency", rabi_frequency, true);
        add(&mut text, "t1", t1, self.t1.is_some());
        add(&mut text, "t2", t2, self.t2.is_some());
        match self.direction {
            Some(PhaseDirection::Ahead) => text += "phase_direction = \"ahead\"\n",
            Some(PhaseDirection::Behind) => text += "phase_direction = \"behind\"\n",
            None => {}
        }

        let readout = self.pulses.readout_frequency.filter(|value| *value > 0.0);
        let readout = readout.ok_or_else(|| missing("readout frequency"))?;
        let amplitude = self.pulses.readout_amplitude.filter(|value| *value > 0.0);
        let amplitude = amplitude.ok_or_else(|| missing("readout amplitude"))?;
        // one reads best between the dips of |0> and of |1>
        let dip = readout - DISPERSIVE_SHIFT / 2.0;
        let critical = CRITICAL_RATIO * amplitude * get_gain(hardware, name, "res", "ro");
        let _ = writeln!(text, "\n[simulator.chip.resonators.{name}]");
        add(&mut text, "frequency", dip, true);
        add(&mut text, "dispersive_shift", DISPERSIVE_SHIFT, false);
        add(&mut text, "bare_frequency", dip + BARE_SHIFT, false);
        add(&mut text, "critical_amplitude", critical, false);
        add(&mut text, "internal_quality", 60000.0, false);
        add(&mut text, "coupling_quality", 20000.0, false);
        Ok(text)
    }
}

/// The section of the coupler between two qubits; nothing if no flux line goes to it
fn describe_coupler(first: &str, second: &str, hardware: &Value) -> String {
    let [first, second] = [first, second].map(get_wired_name);
    let names = [format!("{first}_{second}"), format!("{second}_{first}")];
    let Some(name) = names.iter().find(|name| is_wired(hardware, name)) else {
        return String::new();
    };
    format!(
        "\n[simulator.chip.couplers.{name}]\n{COUPLER_VALUES}\
         \n[simulator.chip.couplers.{name}.couplings]\n{first} = 0.1e9{EXAMPLE}\n{second} = 0.1e9{EXAMPLE}\n"
    )
}

/// Whether the hardware config connects an output to the coupler's flux line
fn is_wired(hardware: &Value, coupler: &str) -> bool {
    let port = format!("{coupler}:fl");
    let graph = hardware["connectivity"]["graph"].as_array();
    graph.into_iter().flatten().any(|edge| {
        let mut ends = edge.as_array().into_iter().flatten();
        ends.any(|end| end.as_str() == Some(&port))
    })
}

/// The qubit's name in the hardware config, as q06 for q6
fn get_wired_name(name: &str) -> String {
    let number = name.strip_prefix('q').and_then(|id| id.parse().ok());
    number.map_or_else(|| name.to_owned(), get_element_name)
}

/// What is left of an amplitude after the attenuation of the output that a line is on
fn get_gain(hardware: &Value, name: &str, line: &str, clock: &str) -> f64 {
    let port_clock = format!("{name}:{line}-{name}.{clock}");
    let attenuation = &hardware["hardware_options"]["output_att"][port_clock];
    10f64.powf(-attenuation.as_f64().unwrap_or(0.0) / 20.0)
}

/// The anharmonicity between the two frequencies that the tuner starts from
fn read_anharmonicity(guesses: &toml::Table, name: &str) -> Option<f64> {
    let qubit = guesses.get("device")?.get("qubit")?.get(name)?;
    let read = |key: &str| qubit.get(key)?.as_float();
    let anharmonicity = read("VNA_f12_frequency")? - read("VNA_f01_frequency")?;
    (anharmonicity != 0.0).then_some(anharmonicity)
}

/// The calibrated value; none for a 0, which stands for one that is not known
fn get_known(value: Option<&CalibrationValue<f64>>) -> Option<f64> {
    value.map(|value| value.value).filter(|value| *value != 0.0)
}

/// Adds a value to a section, marked if it is but an example
fn add(text: &mut String, name: &str, value: f64, is_known: bool) {
    let comment = if is_known { "" } else { EXAMPLE };
    let _ = writeln!(text, "{name} = {value:e}{comment}");
}

fn read_toml(file: &Path) -> Result<toml::Table, String> {
    let text = std::fs::read_to_string(file).map_err(|error| describe_failure(file, error))?;
    toml::from_str(&text).map_err(|error| describe_failure(file, error))
}

fn write(file: &Path, text: &str) -> Result<(), String> {
    std::fs::write(file, text).map_err(|error| describe_failure(file, error))
}

/// What the calibration of a qubit lacks for a twin
fn describe_gap(qubit: &str, what: &str) -> String {
    format!("{qubit} has no {what} in the calibration of the real chip: calibrate that first")
}

fn describe_failure(file: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", file.display())
}

fn to_message(error: impl std::fmt::Display) -> String {
    error.to_string()
}
