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

//! A simulated device's chip behind qrace-control's twin of its cluster: the chip of its runner
//! config's simulator section, wired as its hardware config connects the cluster to it

use std::collections::BTreeMap;
use std::path::Path;

use indexmap::IndexMap;
use qrace_twin::{
    BiasLine, Chip, Connector, Coupler, Feedline, FluxLine, PhaseDirection as TwinPhaseDirection,
    Resonator, Transmon, Wiring,
};
use regex::Regex;
use serde_json::Value;

use crate::libs::circuits::get_default_phase_direction;
use crate::libs::config::device_parameters::{ChipConfig, ChipCoupler, PhaseDirection};
use crate::libs::config::instruments::ModuleConfig;
use crate::libs::executor::ExecutorError;

/// The frequency of the mixer that takes a coupler's flux line down to its modulation
pub const CZ_MIXER_FREQUENCY: f64 = 4.4e9;

/// The error of instruments and a config that do not go together
fn get_refusal(message: impl Into<String>) -> ExecutorError {
    ExecutorError::Refused(message.into())
}

/// The chip as qrace-control's twin takes it, the hardware config's LOs saying where a phase
/// shift moves the carriers of the qubits that the chip does not say it of
pub fn get_chip(chip: &ChipConfig, hardware_config: &Value) -> Result<Chip, ExecutorError> {
    let transmons = get_transmons(chip, hardware_config);
    let resonators = get_resonators(chip);
    let mut couplers = BTreeMap::new();
    for (name, coupler) in &chip.couplers {
        couplers.insert(name.clone(), get_coupler(name, coupler)?);
    }
    let noise_seed = chip
        .noise_seed
        .map(u64::try_from)
        .transpose()
        .map_err(|_| get_refusal("the chip's noise_seed is below 0"))?;
    let flux_phase_bins = u32::try_from(chip.flux_phase_bins)
        .map_err(|_| get_refusal("the chip's flux_phase_bins is not from 0 up"))?;
    Ok(Chip {
        transmons,
        resonators,
        couplers,
        static_zz: chip.should_simulate_static_zz,
        noise_seed,
        flux_phase_bins: (flux_phase_bins != 0).then_some(flux_phase_bins),
    })
}

/// The chip's transmons as the twin takes them
fn get_transmons(chip: &ChipConfig, hardware_config: &Value) -> BTreeMap<String, Transmon> {
    let mut transmons = BTreeMap::new();
    for (name, qubit) in &chip.qubits {
        let phase_direction = qubit.phase_direction.unwrap_or_else(|| {
            get_default_phase_direction(name, Some(qubit.frequency), Some(hardware_config))
        });
        let phase_direction = match phase_direction {
            PhaseDirection::Ahead => TwinPhaseDirection::Ahead,
            PhaseDirection::Behind => TwinPhaseDirection::Behind,
        };
        let transmon = Transmon {
            frequency: qubit.frequency,
            anharmonicity: qubit.anharmonicity,
            rabi_frequency: qubit.rabi_frequency,
            t1: qubit.t1,
            t2: qubit.t2,
            phase_direction,
            residual_population: Default::default(),
            frequency_drift: Default::default(),
        };
        transmons.insert(name.clone(), transmon);
    }
    transmons
}

/// The chip's resonators as the twin takes them
fn get_resonators(chip: &ChipConfig) -> BTreeMap<String, Resonator> {
    let mut resonators = BTreeMap::new();
    for (name, resonator) in &chip.resonators {
        let resonator = Resonator {
            frequency: resonator.frequency,
            dispersive_shift: resonator.dispersive_shift,
            bare_frequency: resonator.bare_frequency,
            critical_amplitude: resonator.critical_amplitude,
            internal_quality: resonator.internal_quality,
            coupling_quality: resonator.coupling_quality,
        };
        resonators.insert(name.clone(), resonator);
    }
    resonators
}

/// The coupler of the name, which is that of its two qubits, as q12_q13
fn get_coupler(name: &str, coupler: &ChipCoupler) -> Result<Coupler, ExecutorError> {
    let qubits: Vec<&str> = name.split('_').collect();
    let [first, second] = qubits[..] else {
        return Err(get_refusal(format!(
            "the chip's coupler {name} is not named after two qubits, as q12_q13"
        )));
    };
    let coupling = |qubit: &str| {
        coupler.couplings.get(qubit).copied().ok_or_else(|| {
            get_refusal(format!(
                "the chip's coupler {name} has no coupling to {qubit}"
            ))
        })
    };
    Ok(Coupler {
        transmons: [first.to_owned(), second.to_owned()],
        max_frequency: coupler.max_frequency,
        anharmonicity: coupler.anharmonicity,
        couplings: [coupling(first)?, coupling(second)?],
        direct_coupling: Default::default(),
        asymmetry: coupler.asymmetry,
        t1: coupler.t1,
        t2: coupler.t2,
        flux_offset: coupler.flux_offset,
        flux_per_current: coupler.flux_per_current,
        // the chip's flux is per amplitude of the pulse the cluster plays; the twin's,
        // per amplitude at the chip, which the CZ mixer halves
        flux_per_amplitude: coupler.flux_per_amplitude * 2.0,
    })
}

/// The cluster's wiring to the chip: the outputs the hardware config connects to its
/// qubits' drive lines, its couplers' flux lines, through the CZ mixer, and its resonators'
/// feedlines, each read on its module's input
///
/// `biases` is the SPI rack's DAC that biases each coupler; those of couplers the chip
/// lacks are left out.
pub fn get_wiring(
    chip: &ChipConfig,
    hardware_config: &Value,
    cluster: &str,
    biases: &BTreeMap<String, BiasLine>,
) -> Result<Wiring, ExecutorError> {
    let lines = connect_lines(chip, hardware_config, cluster)?;
    let feedlines = get_feedlines(lines.readouts, cluster, chip.readout_noise);
    let mut chip_biases = BTreeMap::new();
    for (name, bias) in biases {
        if chip.couplers.contains_key(name.as_str()) {
            chip_biases.insert(name.clone(), bias.clone());
        }
    }
    Ok(Wiring {
        drives: lines.drives,
        fluxes: lines.fluxes,
        feedlines,
        biases: chip_biases,
        crosstalk: Default::default(),
        synq: Default::default(),
    })
}

/// What the cluster's outputs reach on the chip
#[derive(Default)]
struct Lines {
    drives: BTreeMap<String, Connector>,
    fluxes: BTreeMap<String, FluxLine>,
    /// the qubits whose resonators each output reads, by its slot and index
    readouts: BTreeMap<(u32, u32), Vec<String>>,
}

/// An output of the cluster that the hardware config connects to a port of the chip
// `'c`: the names are borrowed from the hardware config rather than copied
struct Connection<'c> {
    slot: u32,
    index: u32,
    /// the qubit or coupler
    element: &'c str,
    /// which of its lines: `mw`, `fl` or `res`
    line: &'c str,
}

/// The outputs that reach the chip's drive lines, flux lines and feedlines
fn connect_lines(
    chip: &ChipConfig,
    hardware_config: &Value,
    cluster: &str,
) -> Result<Lines, ExecutorError> {
    let mut lines = Lines::default();
    for connection in list_output_connections(hardware_config, cluster)? {
        let Connection {
            slot,
            index,
            element,
            line,
        } = connection;
        if line == "mw" && chip.qubits.contains_key(element) {
            let port = get_connector(cluster, slot, index);
            lines.drives.insert(element.to_owned(), port);
        } else if line == "fl" && chip.couplers.contains_key(element) {
            let flux = FluxLine {
                port: get_connector(cluster, slot, index),
                mixer_frequency: Some(CZ_MIXER_FREQUENCY),
            };
            lines.fluxes.insert(element.to_owned(), flux);
        } else if line == "res" && chip.qubits.contains_key(element) {
            lines
                .readouts
                .entry((slot, index))
                .or_default()
                .push(element.to_owned());
        }
    }
    Ok(lines)
}

/// The output, or input, of a cluster's module
fn get_connector(cluster: &str, slot: u32, index: u32) -> Connector {
    Connector {
        component: cluster.to_owned(),
        slot,
        index,
        gain: Default::default(),
    }
}

/// A feedline for each output that reads resonators, read on its module's input
fn get_feedlines(
    readouts: BTreeMap<(u32, u32), Vec<String>>,
    cluster: &str,
    noise: f64,
) -> Vec<Feedline> {
    let mut feedlines = Vec::new();
    for ((slot, index), transmons) in readouts {
        feedlines.push(Feedline {
            transmons,
            source: get_connector(cluster, slot, index),
            sink: get_connector(cluster, slot, 0),
            delay: 0,
            noise,
        });
    }
    feedlines
}

/// The cluster's outputs in the hardware config's connectivity graph, whose edges join an
/// output, `{cluster}.module{slot}.complex_output_{index}`, and a port, `{element}:{line}`
fn list_output_connections<'c>(
    hardware_config: &'c Value,
    cluster: &str,
) -> Result<Vec<Connection<'c>>, ExecutorError> {
    let output =
        Regex::new(r"^(?P<cluster>.+)\.module(?P<slot>[0-9]+)\.complex_output_(?P<index>[0-9]+)$")
            .map_err(|error| get_refusal(error.to_string()))?;
    let graph = hardware_config
        .pointer("/connectivity/graph")
        .and_then(Value::as_array);
    let mut connections = Vec::new();
    for edge in graph.into_iter().flatten() {
        let Some([first, second]) = edge.as_array().map(Vec::as_slice) else {
            continue;
        };
        // an edge may name its ends either way round
        for (end, port) in [(first, second), (second, first)] {
            let (Some(end), Some(port)) = (end.as_str(), port.as_str()) else {
                continue;
            };
            let Some(matched) = output.captures(end) else {
                continue;
            };
            let Some((element, line)) = port.split_once(':') else {
                continue;
            };
            if &matched["cluster"] != cluster {
                continue;
            }
            let number = |name: &str| {
                matched[name]
                    .parse::<u32>()
                    .map_err(|error| get_refusal(format!("{end}: {error}")))
            };
            connections.push(Connection {
                slot: number("slot")?,
                index: number("index")?,
                element,
                line,
            });
        }
    }
    Ok(connections)
}

/// The DAC of the SPI rack that biases each coupler, as tergite-tuner's SPI config gives
/// them: each coupler's spi_module_number and dac_name, as dac0 to dac3
pub fn get_biases(
    spi_config: &toml::Table,
    rack: &str,
) -> Result<BTreeMap<String, BiasLine>, ExecutorError> {
    let mut biases = BTreeMap::new();
    for (coupler, section) in spi_config {
        biases.insert(coupler.clone(), read_bias_line(coupler, section, rack)?);
    }
    Ok(biases)
}

/// The DAC that the coupler's section of the SPI config gives
fn read_bias_line(
    coupler: &str,
    section: &toml::Value,
    rack: &str,
) -> Result<BiasLine, ExecutorError> {
    let name = section
        .get("dac_name")
        .ok_or_else(|| get_refusal(format!("{coupler} has no dac_name")))?;
    // a value that is not a string is quoted as TOML writes it
    let name = match name.as_str() {
        Some(name) => name.to_owned(),
        None => name.to_string(),
    };
    let dac = match name.as_str() {
        "dac0" => 0,
        "dac1" => 1,
        "dac2" => 2,
        "dac3" => 3,
        _ => {
            return Err(get_refusal(format!(
                "{coupler}'s dac_name {name} is not dac0 to dac3"
            )));
        }
    };
    let module = section
        .get("spi_module_number")
        .and_then(toml::Value::as_integer);
    let Some(Ok(module)) = module.map(u8::try_from) else {
        return Err(get_refusal(format!(
            "{coupler}'s spi_module_number is not a module's"
        )));
    };
    Ok(BiasLine {
        component: rack.to_owned(),
        module,
        dac,
        resistance: Default::default(),
    })
}

/// Reads the SPI config and gets its couplers' DACs
pub(crate) fn read_biases(
    spi_config: &Path,
    rack: &str,
) -> Result<BTreeMap<String, BiasLine>, ExecutorError> {
    let text = std::fs::read_to_string(spi_config)
        .map_err(|error| ExecutorError::io(spi_config, error))?;
    let table = toml::from_str(&text)
        .map_err(|error| get_refusal(format!("{}: {error}", spi_config.display())))?;
    get_biases(&table, rack)
}

/// The twin's type of each of a cluster's modules, by slot
pub fn get_modules(
    modules: &IndexMap<String, ModuleConfig>,
) -> Result<BTreeMap<u32, String>, ExecutorError> {
    let mut types = BTreeMap::new();
    for (slot, module) in modules {
        let number = slot
            .trim()
            .parse()
            .map_err(|_| get_refusal(format!("module {slot} is not a slot's number")))?;
        let module_type = module
            .instrument_type
            .to_ascii_lowercase()
            .replace('_', "-");
        types.insert(number, module_type);
    }
    Ok(types)
}
