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

//! The instruments of a device, which instruments.yml lists: its clusters, by name and
//! address, and its SPI rack

use std::path::Path;

use indexmap::IndexMap;
use serde_json::{Map, Value};

use crate::libs::config::lax::Fields;
use crate::libs::config::{ConfigError, ValidationError};

const TITLE: &str = "Instruments";
const TOP_LEVEL_TYPES: [&str; 5] = [
    "Cluster",
    "LocalOscillator",
    "IQMixer",
    "OpticalModulator",
    "SPI-Rack",
];
const MODULE_TYPES: [&str; 5] = ["QCM", "QRM", "QCM_RF", "QRM_RF", "QTM"];

/// marks a key of a YAML mapping that was not a string
pub(crate) const NOT_A_STRING: char = '\u{0}';

/// The configuration of a module in a cluster
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfig {
    pub instrument_type: String,
    /// the module's other fields
    pub extra: Map<String, Value>,
}

/// A top-level instrument
#[derive(Debug, Clone, PartialEq)]
pub struct InstrumentConfig {
    pub instrument_type: String,
    pub reference: Option<String>,
    pub modules: Option<IndexMap<String, ModuleConfig>>,
    /// of a Cluster
    pub ip_address: Option<String>,
    pub is_dummy: Option<bool>,
    /// of an SPI rack
    pub port: Option<String>,
    /// seconds to wait between the experiments of a job
    pub experiment_delay: f64,
    pub extra: Map<String, Value>,
}

/// The device's instruments by name, in the file's order
#[derive(Debug, Clone, PartialEq)]
pub struct Instruments(pub IndexMap<String, InstrumentConfig>);

impl Instruments {
    /// Loads the instruments from a YAML file
    pub fn from_yaml(file: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(file).map_err(|error| ConfigError::io(file, error))?;
        let document: serde_yaml_ng::Value =
            serde_yaml_ng::from_str(&text).map_err(|error| ConfigError::parse(file, error))?;
        Self::from_value(&convert_to_json(document))
    }

    /// The instruments the document lists, all of them valid
    fn from_value(document: &Value) -> Result<Self, ConfigError> {
        let Some(document) = document.as_object() else {
            return Err(ValidationError::value(TITLE, "the file is not a mapping").into());
        };
        let instruments = read_instruments(document)?;
        for (name, instrument) in &instruments {
            if let Some(problem) = find_problem(name, instrument) {
                return Err(ValidationError::value(TITLE, problem).into());
            }
        }
        Ok(Self(instruments))
    }

    /// The config of the SPI rack, or none if the file lists none
    pub fn spi_rack(&self) -> Option<(&str, &InstrumentConfig)> {
        self.find_by_type("SPI-Rack")
    }

    /// Seconds to wait between consecutive experiments, the first cluster's
    pub fn experiment_delay(&self) -> f64 {
        match self.find_by_type("Cluster") {
            Some((_, cluster)) => cluster.experiment_delay,
            None => 0.0,
        }
    }

    /// The first instrument of the type, and its name
    fn find_by_type(&self, kind: &str) -> Option<(&str, &InstrumentConfig)> {
        self.0
            .iter()
            .find(|(_, instrument)| instrument.instrument_type == kind)
            .map(|(name, instrument)| (name.as_str(), instrument))
    }
}

/// Reads every instrument, then gives all that is invalid together
fn read_instruments(
    document: &Map<String, Value>,
) -> Result<IndexMap<String, InstrumentConfig>, ValidationError> {
    let mut errors = Vec::new();
    let mut instruments = IndexMap::new();
    for (name, value) in document {
        let mut fields = Fields::new(value, vec![name.as_str().into()], &mut errors);
        instruments.insert(name.clone(), read_instrument(&mut fields));
    }
    if !errors.is_empty() {
        return Err(ValidationError {
            title: TITLE.to_owned(),
            errors,
        });
    }
    Ok(instruments)
}

/// Reads an instrument's fields, noting what is invalid in them
fn read_instrument(fields: &mut Fields) -> InstrumentConfig {
    let instrument_type = fields.read_required_str("instrument_type");
    if let Some(kind) = &instrument_type
        && !TOP_LEVEL_TYPES.contains(&kind.as_str())
    {
        fields.note_value_error(
            "instrument_type",
            format!(
                "Invalid top-level instrument_type '{kind}'. Allowed types: {}",
                format_set(&TOP_LEVEL_TYPES)
            ),
        );
    }
    let reference = fields.read_optional_str("ref");
    let modules = fields.read_optional_table("modules", |fields, _| read_module(fields));
    InstrumentConfig {
        instrument_type: instrument_type.unwrap_or_default(),
        reference,
        modules,
        ip_address: fields.read_optional_str("ip_address"),
        is_dummy: fields.read_optional_bool("is_dummy"),
        port: fields.read_optional_str("port"),
        experiment_delay: fields.read_float_or("experiment_delay", 0.0),
        extra: fields.collect_others(&[
            "instrument_type",
            "ref",
            "modules",
            "ip_address",
            "is_dummy",
            "port",
            "experiment_delay",
        ]),
    }
}

/// Reads a cluster's module's fields, noting what is invalid in them
fn read_module(fields: &mut Fields) -> ModuleConfig {
    let instrument_type = fields.read_required_str("instrument_type");
    if let Some(kind) = &instrument_type
        && !MODULE_TYPES.contains(&kind.as_str())
    {
        fields.note_value_error(
            "instrument_type",
            format!(
                "Invalid module instrument_type '{kind}'. Allowed types: {}",
                format_set(&MODULE_TYPES)
            ),
        );
    }
    ModuleConfig {
        instrument_type: instrument_type.unwrap_or_default(),
        extra: fields.collect_others(&["instrument_type"]),
    }
}

/// What is wrong with a valid instrument, by its type
fn find_problem(name: &str, instrument: &InstrumentConfig) -> Option<String> {
    let is_missing = |value: &Option<String>| value.as_deref().unwrap_or("").is_empty();
    match instrument.instrument_type.as_str() {
        "Cluster" if !is_cluster_name(name) => Some(format!(
            "Cluster name '{name}' does not match expected pattern 'cluster<number>'."
        )),
        "Cluster" if is_missing(&instrument.ip_address) => {
            Some(format!("Cluster '{name}' must specify an ip_address."))
        }
        "SPI-Rack" if is_missing(&instrument.port) => {
            Some(format!("SPI-Rack '{name}' must specify a serial 'port'."))
        }
        _ => None,
    }
}

/// Whether the name is `cluster<number>`, as a cluster's must be
fn is_cluster_name(name: &str) -> bool {
    let Some(start) = name.get(..7) else {
        return false;
    };
    start.eq_ignore_ascii_case("cluster")
        && name.len() > 7
        && name[7..].bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// The items as Python writes a set of them
fn format_set(items: &[&str]) -> String {
    let items: Vec<String> = items.iter().map(|item| format!("'{item}'")).collect();
    format!("{{{}}}", items.join(", "))
}

/// The YAML value as JSON's, a key that is not a string left as a key pydantic refuses
fn convert_to_json(value: serde_yaml_ng::Value) -> Value {
    use serde_yaml_ng::Value as Yaml;
    match value {
        Yaml::Null => Value::Null,
        Yaml::Bool(flag) => flag.into(),
        Yaml::Number(number) => {
            if let Some(integer) = number.as_i64() {
                integer.into()
            } else if let Some(float) = number.as_f64() {
                Value::from(float)
            } else {
                Value::Null
            }
        }
        Yaml::String(text) => text.into(),
        Yaml::Sequence(items) => items.into_iter().map(convert_to_json).collect(),
        Yaml::Mapping(mapping) => Value::Object(
            mapping
                .into_iter()
                .map(|(key, value)| (convert_to_key(key), convert_to_json(value)))
                .collect(),
        ),
        Yaml::Tagged(tagged) => convert_to_json(tagged.value),
    }
}

/// The key as a string, marked where it is none
fn convert_to_key(key: serde_yaml_ng::Value) -> String {
    match key {
        serde_yaml_ng::Value::String(key) => key,
        other => format!(
            "{NOT_A_STRING}{}",
            serde_yaml_ng::to_string(&other).unwrap_or_default().trim()
        ),
    }
}
