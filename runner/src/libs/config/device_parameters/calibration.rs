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

//! The calibration data of a device, and the seed file it is written to

use std::path::Path;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::config::{CalibrationConfig, RunnerConfig};
use crate::libs::config::datetime::utc_now_str;
use crate::libs::config::lax::{Coerced, parse_int, to_float, to_int, to_str};
use crate::libs::config::{ConfigError, ErrorDetail, Loc, ValidationError, pytoml};

/// A value of a calibration seed, or of a calibration value of no one type
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Scalar {
    Int(i64),
    Float(f64),
    Str(String),
}

impl Scalar {
    /// The value as JSON's; null for a number that is not finite
    fn to_json_value(&self) -> Value {
        match self {
            Scalar::Int(number) => (*number).into(),
            Scalar::Float(number) => {
                // JSON has no number that is not finite
                match serde_json::Number::from_f64(*number) {
                    Some(number) => Value::Number(number),
                    None => Value::Null,
                }
            }
            Scalar::Str(text) => text.clone().into(),
        }
    }
}

/// What a frame plays on: a qubit's drive or readout line, or a coupler's flux line
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FrameKind {
    Drive,
    Readout,
    Coupler,
}

impl FrameKind {
    /// The kind that the name names
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "drive" => Some(Self::Drive),
            "readout" => Some(Self::Readout),
            "coupler" => Some(Self::Coupler),
            _ => None,
        }
    }
}

/// A calibrated value
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationValue<T> {
    pub value: T,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub date: Option<String>,
}

/// A qubit's calibration
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QubitCalibration {
    pub t1_decoherence: Option<CalibrationValue<f64>>,
    pub t2_decoherence: Option<CalibrationValue<f64>>,
    pub frequency: Option<CalibrationValue<f64>>,
    pub anharmonicity: Option<CalibrationValue<f64>>,
    pub readout_assignment_error: Option<CalibrationValue<f64>>,
    pub pi_pulse_amplitude: Option<CalibrationValue<f64>>,
    pub pi_pulse_duration: Option<CalibrationValue<f64>>,
    pub pi_pulse_motzoi: Option<CalibrationValue<f64>>,
    pub pulse_type: Option<CalibrationValue<String>>,
    pub pulse_sigma: Option<CalibrationValue<f64>>,
    pub id: Option<i64>,
    pub index: Option<CalibrationValue<i64>>,
    pub x_position: Option<CalibrationValue<i64>>,
    pub y_position: Option<CalibrationValue<i64>>,
    pub xy_drive_line: Option<CalibrationValue<i64>>,
    pub z_drive_line: Option<CalibrationValue<i64>>,
    /// "q{id}", of the id
    #[serde(default)]
    pub name: Option<String>,
}

/// A readout resonator's calibration
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResonatorCalibration {
    pub acq_delay: Option<CalibrationValue<f64>>,
    pub acq_integration_time: Option<CalibrationValue<f64>>,
    pub frequency: Option<CalibrationValue<f64>>,
    pub pulse_amplitude: Option<CalibrationValue<f64>>,
    pub pulse_delay: Option<CalibrationValue<f64>>,
    pub pulse_duration: Option<CalibrationValue<f64>>,
    pub pulse_type: Option<CalibrationValue<String>>,
    pub id: Option<i64>,
    pub index: Option<CalibrationValue<i64>>,
    pub x_position: Option<CalibrationValue<i64>>,
    pub y_position: Option<CalibrationValue<i64>>,
    pub readout_line: Option<CalibrationValue<i64>>,
    #[serde(default)]
    pub name: Option<String>,
}

/// A coupler's calibration
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CouplerCalibration {
    pub frequency: Option<CalibrationValue<f64>>,
    pub frequency_detuning: Option<CalibrationValue<f64>>,
    pub anharmonicity: Option<CalibrationValue<f64>>,
    pub coupling_strength_02: Option<CalibrationValue<f64>>,
    pub coupling_strength_12: Option<CalibrationValue<f64>>,
    pub cz_pulse_amplitude: Option<CalibrationValue<f64>>,
    pub cz_pulse_dc_bias: Option<CalibrationValue<f64>>,
    pub cz_pulse_phase_offset: Option<CalibrationValue<f64>>,
    pub cz_pulse_duration_before: Option<CalibrationValue<f64>>,
    pub cz_pulse_duration_rise: Option<CalibrationValue<f64>>,
    pub cz_pulse_duration_constant: Option<CalibrationValue<f64>>,
    pub control_rz_lambda: Option<CalibrationValue<Scalar>>,
    pub target_rz_lambda: Option<CalibrationValue<Scalar>>,
    pub pulse_type: Option<CalibrationValue<String>>,
    pub id: Option<i64>,
    /// its qubits' names joined by an underscore
    pub full_name: Option<String>,
    pub control_qubit: Option<String>,
    pub target_qubit: Option<String>,
    /// "u{id}", of the id
    #[serde(default)]
    pub short_name: Option<String>,
}

/// A frame a pulse-level job may play on, at its calibrated frequency
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PulseFrame {
    pub name: String,
    pub kind: FrameKind,
    /// the physical qubits it acts on, as a job numbers them
    pub qubits: Vec<i64>,
    /// in hertz
    pub frequency: f64,
}

/// A gate's calibrated pulses as an OpenPulse defcal
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateDefcal {
    pub gate: String,
    pub qubits: Vec<i64>,
    pub program: String,
}

/// The calibration data of a device
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceCalibration {
    pub name: String,
    pub version: String,
    pub qubits: Vec<QubitCalibration>,
    pub resonators: Option<Vec<ResonatorCalibration>>,
    pub couplers: Option<Vec<CouplerCalibration>>,
    pub discriminators: Option<Map<String, Value>>,
    /// those of a device that takes pulse-level jobs
    pub frames: Option<Vec<PulseFrame>>,
    pub defcals: Option<Vec<GateDefcal>>,
    pub last_calibrated: String,
}

impl DeviceCalibration {
    /// The calibration of the runner config's seed, calibrated now
    pub fn from_config(config: &RunnerConfig) -> Result<Self, ConfigError> {
        let seed = config.calibration_config.as_ref().ok_or_else(|| {
            ConfigError::Refused("calibration_config is None on runner config".to_owned())
        })?;
        let qubits = read_records(seed, "qubit", &seed.qubit, "QubitCalibration", read_qubit)?;
        let resonators = read_records(
            seed,
            "readout_resonator",
            &seed.readout_resonator,
            "ResonatorCalibration",
            read_resonator,
        )?;
        let coupling = &config.device_config.coupling_dict;
        let couplers = read_records(
            seed,
            "coupler",
            &seed.coupler,
            "CouplerCalibration",
            |record| read_coupler(record, coupling),
        )?;
        let discriminators = get_discriminators(seed);
        Ok(Self {
            name: config.general_config.name.clone(),
            version: config.general_config.version.clone(),
            qubits,
            resonators: Some(resonators),
            couplers: Some(couplers),
            discriminators: Some(discriminators),
            frames: None,
            defcals: None,
            last_calibrated: utc_now_str(),
        })
    }

    /// The calibration config of a seed file, with each value's unit
    pub fn to_calibration_config(&self) -> Result<CalibrationConfig, ConfigError> {
        let qubits = to_tables(&self.qubits)?;
        let resonators = to_tables(self.resonators.as_deref().unwrap_or_default())?;
        let couplers = to_tables(self.couplers.as_deref().unwrap_or_default())?;
        let mut config = Map::new();
        config.insert(
            "units".to_owned(),
            get_unit_tables(&qubits, &couplers, &resonators),
        );
        config.insert("qubit".to_owned(), collect_values(&qubits));
        config.insert("coupler".to_owned(), collect_values(&couplers));
        config.insert("readout_resonator".to_owned(), collect_values(&resonators));
        if let Some(discriminators) = &self.discriminators {
            config.insert("discriminators".to_owned(), discriminators.clone().into());
        }
        Ok(CalibrationConfig::from_value(&config.into())?)
    }

    /// Reads a calibration from its JSON, naming its parts of their ids
    pub fn from_json(text: &str) -> serde_json::Result<Self> {
        let mut calibration: Self = serde_json::from_str(text)?;
        calibration.name_by_ids();
        Ok(calibration)
    }

    /// Names each qubit, resonator and coupler by its id
    fn name_by_ids(&mut self) {
        for qubit in &mut self.qubits {
            qubit.name = qubit.id.map(|id| format!("q{id}"));
        }
        for resonator in self.resonators.iter_mut().flatten() {
            resonator.name = resonator.id.map(|id| format!("q{id}"));
        }
        for coupler in self.couplers.iter_mut().flatten() {
            coupler.short_name = coupler.id.map(|id| format!("u{id}"));
        }
    }
}

/// Writes the calibration to the seed file, which the runner config is read with
pub fn save_calibration_seed(
    calibration: &DeviceCalibration,
    file: &Path,
) -> Result<(), ConfigError> {
    let config = calibration.to_calibration_config()?;
    let mut seed = Map::new();
    seed.insert(
        "calibration_config".to_owned(),
        serde_json::to_value(config).map_err(|error| ConfigError::parse(file, error))?,
    );
    std::fs::write(file, pytoml::dumps(&seed)).map_err(|error| ConfigError::io(file, error))
}

/// Each record as a table of its fields
// generic over `T`: a qubit's, resonator's or coupler's calibration
fn to_tables<T: Serialize>(items: &[T]) -> Result<Vec<Map<String, Value>>, ConfigError> {
    let mut tables = Vec::with_capacity(items.len());
    for item in items {
        let table = serde_json::to_value(item)
            .and_then(serde_json::from_value)
            .map_err(|error| ConfigError::Refused(error.to_string()))?;
        tables.push(table);
    }
    Ok(tables)
}

/// The `units` section of a seed: those of each kind of record
fn get_unit_tables(
    qubits: &[Map<String, Value>],
    couplers: &[Map<String, Value>],
    resonators: &[Map<String, Value>],
) -> Value {
    let mut unit_tables = Map::new();
    unit_tables.insert("qubit".to_owned(), collect_units(qubits));
    unit_tables.insert("coupler".to_owned(), collect_units(couplers));
    unit_tables.insert("readout_resonator".to_owned(), collect_units(resonators));
    unit_tables.insert("discriminators".to_owned(), Value::Object(Map::new()));
    unit_tables.into()
}

/// Each field's unit, as the first of the records gives it
fn collect_units(tables: &[Map<String, Value>]) -> Value {
    let mut units = Map::new();
    let skipped = ["id", "name", "short_name", "control_qubit", "target_qubit"];
    if let Some(first) = tables.first() {
        for (key, value) in first {
            if !value.is_null() && !skipped.contains(&key.as_str()) {
                let unit = value.get("unit").unwrap_or(value);
                units.insert(key.clone(), unit.clone());
            }
        }
    }
    Value::Object(units)
}

/// The records with each field's value without its unit
fn collect_values(tables: &[Map<String, Value>]) -> Value {
    let mut records = Vec::with_capacity(tables.len());
    for table in tables {
        let mut record = Map::new();
        for (key, value) in table {
            if !value.is_null() {
                record.insert(key.clone(), value.get("value").unwrap_or(value).clone());
            }
        }
        records.push(Value::Object(record));
    }
    records.into()
}

/// The seed's discriminators: by their kind, then by qubit
fn get_discriminators(seed: &CalibrationConfig) -> Map<String, Value> {
    let mut discriminators = Map::new();
    for (name, qubits) in &seed.discriminators {
        let mut by_qubit = Map::new();
        for (qubit, values) in qubits {
            let mut table = Map::new();
            for (key, value) in values {
                table.insert(key.clone(), value.to_json_value());
            }
            by_qubit.insert(qubit.clone(), Value::Object(table));
        }
        discriminators.insert(name.clone(), Value::Object(by_qubit));
    }
    discriminators
}

/// A record of the seed: its values by their names
type Seed = IndexMap<String, Scalar>;

/// One record of the seed, its values with their units, and what is invalid in it
// `'a`: it borrows the seed's record and the list its errors go to, for one reading of it
struct Record<'a> {
    values: &'a Seed,
    units: Option<&'a IndexMap<String, String>>,
    loc: Vec<Loc>,
    errors: &'a mut Vec<ErrorDetail>,
}

impl Record<'_> {
    /// The unit the seed gives the field
    fn get_unit(&self, name: &str) -> String {
        let unit = match self.units {
            Some(units) => units.get(name),
            None => None,
        };
        unit.cloned().unwrap_or_default()
    }

    /// Notes that the field's value is invalid
    fn note_failure(&mut self, name: &str, kind: &'static str, msg: String) {
        let input = self.values.get(name).map(Scalar::to_json_value);
        let mut loc = self.loc.clone();
        loc.push(name.into());
        self.errors.push(ErrorDetail {
            kind,
            loc,
            msg,
            input,
        });
    }

    /// The value coerced by `coerce`, noting what it refuses; none if missing or refused
    // `T` is whatever it is coerced to, and `FnOnce` a coercion that is called once
    fn get_coerced<T>(
        &mut self,
        name: &str,
        coerce: impl FnOnce(&Value) -> Coerced<T>,
    ) -> Option<T> {
        match coerce(&self.values.get(name)?.to_json_value()) {
            Ok(value) => Some(value),
            Err((kind, msg)) => {
                self.note_failure(name, kind, msg);
                None
            }
        }
    }

    /// The value coerced by `coerce`, with its unit
    fn get_with_unit<T>(
        &mut self,
        name: &str,
        coerce: impl FnOnce(&Value) -> Coerced<T>,
    ) -> Option<CalibrationValue<T>> {
        let value = self.get_coerced(name, coerce)?;
        Some(CalibrationValue {
            value,
            unit: self.get_unit(name),
            date: None,
        })
    }

    /// A number, with its unit
    fn get_float(&mut self, name: &str) -> Option<CalibrationValue<f64>> {
        self.get_with_unit(name, to_float)
    }

    /// A whole number, with its unit
    fn get_int(&mut self, name: &str) -> Option<CalibrationValue<i64>> {
        self.get_with_unit(name, to_int)
    }

    /// A string, with its unit
    fn get_text(&mut self, name: &str) -> Option<CalibrationValue<String>> {
        self.get_with_unit(name, to_str)
    }

    /// The value as the seed gives it, with its unit
    fn get_scalar(&mut self, name: &str) -> Option<CalibrationValue<Scalar>> {
        let value = self.values.get(name)?.clone();
        Some(CalibrationValue {
            value,
            unit: self.get_unit(name),
            date: None,
        })
    }

    /// The id, a number or a name like "q1"; a number's fraction is cut where `truncated`,
    /// and else refused
    fn get_id(&mut self, prefix: char, truncated: bool) -> Option<i64> {
        let id = match self.values.get("id") {
            Some(Scalar::Str(name)) => parse_int(name.trim_start_matches(prefix))
                .ok_or_else(|| format!("invalid literal for int() with base 10: '{name}'")),
            Some(Scalar::Int(number)) => Ok(*number),
            Some(Scalar::Float(number)) if truncated || number.fract() == 0.0 => Ok(*number as i64),
            Some(Scalar::Float(_)) => {
                self.note_failure(
                    "id",
                    "int_from_float",
                    "Input should be a valid integer, got a number with a fractional part"
                        .to_owned(),
                );
                return None;
            }
            None => {
                self.note_failure("id", "missing", "Field required".to_owned());
                return None;
            }
        };
        match id {
            Ok(id) => Some(id),
            Err(message) => {
                self.note_failure("id", "value_error", format!("Value error, {message}"));
                None
            }
        }
    }
}

/// Reads each record of a kind, refusing the first that is invalid
// `read` is the reader of that kind, giving a `T`
fn read_records<T>(
    seed: &CalibrationConfig,
    kind: &str,
    values: &[Seed],
    title: &str,
    read: impl Fn(&mut Record) -> T,
) -> Result<Vec<T>, ValidationError> {
    let units = seed.units.get(kind);
    let mut result = Vec::with_capacity(values.len());
    for (index, values) in values.iter().enumerate() {
        let mut errors = Vec::new();
        let item = read(&mut Record {
            values,
            units,
            loc: vec![index.into()],
            errors: &mut errors,
        });
        if !errors.is_empty() {
            return Err(ValidationError {
                title: title.to_owned(),
                errors,
            });
        }
        result.push(item);
    }
    Ok(result)
}

/// A qubit's calibration of its record
fn read_qubit(record: &mut Record) -> QubitCalibration {
    let id = record.get_id('q', true);
    let pulse_sigma = if record.values.contains_key("pulse_sigma") {
        record.get_float("pulse_sigma")
    } else {
        Some(CalibrationValue {
            value: 0.0,
            unit: String::new(),
            date: None,
        })
    };
    QubitCalibration {
        t1_decoherence: record.get_float("t1_decoherence"),
        t2_decoherence: record.get_float("t2_decoherence"),
        frequency: record.get_float("frequency"),
        anharmonicity: record.get_float("anharmonicity"),
        readout_assignment_error: record.get_float("readout_assignment_error"),
        pi_pulse_amplitude: record.get_float("pi_pulse_amplitude"),
        pi_pulse_duration: record.get_float("pi_pulse_duration"),
        pi_pulse_motzoi: record.get_float("pi_pulse_motzoi"),
        pulse_type: record.get_text("pulse_type"),
        pulse_sigma,
        id,
        index: record.get_int("index"),
        x_position: record.get_int("x_position"),
        y_position: record.get_int("y_position"),
        xy_drive_line: record.get_int("xy_drive_line"),
        z_drive_line: record.get_int("z_drive_line"),
        name: id.map(|id| format!("q{id}")),
    }
}

/// A resonator's calibration of its record
fn read_resonator(record: &mut Record) -> ResonatorCalibration {
    let id = record.get_id('q', true);
    ResonatorCalibration {
        acq_delay: record.get_float("acq_delay"),
        acq_integration_time: record.get_float("acq_integration_time"),
        frequency: record.get_float("frequency"),
        pulse_amplitude: record.get_float("pulse_amplitude"),
        pulse_delay: record.get_float("pulse_delay"),
        pulse_duration: record.get_float("pulse_duration"),
        pulse_type: record.get_text("pulse_type"),
        id,
        index: record.get_int("index"),
        x_position: record.get_int("x_position"),
        y_position: record.get_int("y_position"),
        readout_line: record.get_int("readout_line"),
        name: id.map(|id| format!("q{id}")),
    }
}

/// The coupler's full name, as the seed gives it, or else of its qubits in the device
/// config's coupling_dict
fn find_full_name(
    record: &mut Record,
    id: Option<i64>,
    coupling_dict: &IndexMap<String, (String, String)>,
) -> Option<String> {
    let full_name = record.get_coerced("full_name", to_str);
    if record.values.contains_key("full_name") {
        return full_name;
    }
    let short_name = format!("u{}", id?);
    let Some((first, second)) = coupling_dict.get(&short_name) else {
        record.note_failure(
            "full_name",
            "value_error",
            format!(
                "Value error, coupler {short_name} is in neither the seed's names nor the \
                 device config's coupling_dict"
            ),
        );
        return None;
    };
    Some(format!("{first}_{second}"))
}

/// A coupler's calibration of its record
fn read_coupler(
    record: &mut Record,
    coupling_dict: &IndexMap<String, (String, String)>,
) -> CouplerCalibration {
    let id = record.get_id('u', false);
    let full_name = find_full_name(record, id, coupling_dict);
    let (control_qubit, target_qubit) = read_coupled_qubits(record, full_name.as_deref());
    CouplerCalibration {
        frequency: record.get_float("frequency"),
        frequency_detuning: record.get_float("frequency_detuning"),
        anharmonicity: record.get_float("anharmonicity"),
        coupling_strength_02: record.get_float("coupling_strength_02"),
        coupling_strength_12: record.get_float("coupling_strength_12"),
        cz_pulse_amplitude: record.get_float("cz_pulse_amplitude"),
        cz_pulse_dc_bias: record.get_float("cz_pulse_dc_bias"),
        cz_pulse_phase_offset: record.get_float("cz_pulse_phase_offset"),
        cz_pulse_duration_before: record.get_float("cz_pulse_duration_before"),
        cz_pulse_duration_rise: record.get_float("cz_pulse_duration_rise"),
        cz_pulse_duration_constant: record.get_float("cz_pulse_duration_constant"),
        control_rz_lambda: record.get_scalar("control_rz_lambda"),
        target_rz_lambda: record.get_scalar("target_rz_lambda"),
        pulse_type: record.get_text("pulse_type"),
        id,
        full_name,
        control_qubit,
        target_qubit,
        short_name: id.map(|id| format!("u{id}")),
    }
}

/// The coupler's control and target qubits: one that does not say them takes its name's order
fn read_coupled_qubits(
    record: &mut Record,
    full_name: Option<&str>,
) -> (Option<String>, Option<String>) {
    let mut control_qubit = record.get_coerced("control_qubit", to_str);
    let mut target_qubit = record.get_coerced("target_qubit", to_str);
    if let Some(name) = full_name
        && control_qubit.is_none()
    {
        match name.split('_').collect::<Vec<_>>()[..] {
            [control, target] => {
                control_qubit = Some(control.to_owned());
                target_qubit = Some(target.to_owned());
            }
            _ => record.note_failure(
                "full_name",
                "value_error",
                format!("Value error, {name} does not name two qubits"),
            ),
        }
    }
    (control_qubit, target_qubit)
}
