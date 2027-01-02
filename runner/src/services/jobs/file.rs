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

//! The job file a job is uploaded as, checked as the Python backend's `JobFile` checks it,
//! with its error as pydantic writes it

use std::collections::BTreeMap;
use std::slice;

use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::libs::circuits::{CircuitJobParams, QasmCircuit, RELAXATION_DURATION};
use crate::libs::config;
use crate::libs::validation::json::{self, Dialect, Json};
use crate::libs::validation::values::{Coerced, Refusal, to_bool, to_int, to_str};

const QOBJ_REFUSAL: &str = "the runner takes OpenQASM 3 circuits only, not a qobj; \
                            write them with qrace";

/// A job file
#[derive(Debug, Clone, PartialEq)]
pub struct JobFile {
    pub job_id: String,
    /// its `shots` are at least 1; a number beyond 64 bits is the largest that fits
    pub params: CircuitJobParams,
}

/// A job of an encrypted project, as the cloud sends it. It has none of the fields that a job file must
/// have besides the id, so that a runner that does not know it refuses it
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SealedJobFile {
    pub job_id: String,
    /// the key of the job, encrypted for this runner
    pub sealed_key: String,
    /// the public key that it is encrypted for
    pub sealed_for: String,
    /// the job file, encrypted with the key of the job, in base64
    pub sealed_file: String,
}

/// Circuits that are to be checked and not run
#[derive(Debug, Clone, PartialEq)]
pub struct CheckFile {
    /// as those of a job file
    pub params: CircuitJobParams,
    /// whether they may be pulse-level, false if the file does not say it
    pub is_pulse_allowed: bool,
}

/// One thing wrong with a job file, as pydantic lists it
struct Error {
    refusal: Refusal,
    loc: Vec<String>,
    input: String,
    input_type: &'static str,
}

/// What is wrong with a job file, as it is read
#[derive(Default)]
struct Errors(Vec<Error>);

impl JobFile {
    /// Reads a job file, or gives pydantic's message of what is wrong with it
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        read_file(bytes, "JobFile", Errors::read_job_file)
    }

    /// The seconds the job runs at least, which for most is nearly all: each shot starts with the
    /// transmons relaxing
    pub fn get_min_duration(&self) -> f64 {
        let shots = self.params.shots as f64 * self.params.circuits.len() as f64;
        shots * RELAXATION_DURATION
    }
}

impl SealedJobFile {
    /// Reads the file, or none if it is not such a file
    pub fn read(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

impl CheckFile {
    /// Reads the circuits to check, or gives pydantic's message of what is wrong with the file
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        read_file(bytes, "CheckFile", Errors::read_check_file)
    }
}

impl Errors {
    /// The whole job file
    fn read_job_file(&mut self, value: &Json) -> Option<JobFile> {
        let object = self.read_object(&[], value)?;
        let job_id = self.read_required(object, &[], "job_id", Self::read_text);
        let params = self.read_required(object, &[], "params", Self::read_params);
        self.refuse_extra(object, &[], &["job_id", "params"]);
        Some(JobFile {
            job_id: job_id?,
            params: params?,
        })
    }

    /// The whole file of circuits to check
    fn read_check_file(&mut self, value: &Json) -> Option<CheckFile> {
        let object = self.read_object(&[], value)?;
        let params = self.read_required(object, &[], "params", Self::read_params);
        let is_pulse_allowed =
            self.read_optional(object, &[], "is_pulse_allowed", false, Self::read_flag);
        self.refuse_extra(object, &[], &["params", "is_pulse_allowed"]);
        Some(CheckFile {
            params: params?,
            is_pulse_allowed: is_pulse_allowed?,
        })
    }

    /// The job's circuits and how to run them
    fn read_params(&mut self, loc: &[String], value: &Json) -> Option<CircuitJobParams> {
        if matches!(value, Json::Object(entries) if entries.contains_key("qobj")) {
            let message = format!("Value error, {QOBJ_REFUSAL}");
            self.refuse(loc, "value_error", &message, value);
            return None;
        }
        let object = self.read_object(loc, value)?;
        let circuits = self.read_required(object, loc, "circuits", Self::read_circuits);
        let shots = self.read_required(object, loc, "shots", Self::read_shots);
        let meas_level = self.read_optional(object, loc, "meas_level", 2, Self::read_meas_level);
        // a cluster keeps the mean of the shots' traces only
        let is_raw = meas_level == Some(0);
        let default = if is_raw { "avg" } else { "single" }.to_owned();
        let meas_return =
            self.read_optional(object, loc, "meas_return", default, |errors, loc, value| {
                errors.read_meas_return(loc, value, is_raw)
            });
        let known = ["circuits", "shots", "meas_level", "meas_return"];
        self.refuse_extra(object, loc, &known);
        Some(CircuitJobParams {
            circuits: circuits?,
            shots: shots?,
            meas_level: meas_level?,
            meas_return: meas_return?,
        })
    }

    /// The job's circuits, at least one
    fn read_circuits(&mut self, loc: &[String], value: &Json) -> Option<Vec<QasmCircuit>> {
        let Json::Array(items) = value else {
            self.refuse(loc, "list_type", "Input should be a valid array", value);
            return None;
        };
        if items.is_empty() {
            let message = "List should have at least 1 item after validation, not 0";
            self.refuse(loc, "too_short", message, value);
            return None;
        }
        let circuits: Vec<Option<QasmCircuit>> = items
            .iter()
            .enumerate()
            .map(|(index, item)| self.read_circuit(&[loc, &[index.to_string()]].concat(), item))
            .collect();
        circuits.into_iter().collect()
    }

    /// One circuit of the job
    fn read_circuit(&mut self, loc: &[String], value: &Json) -> Option<QasmCircuit> {
        let object = self.read_object(loc, value)?;
        let name = self.read_required(object, loc, "name", Self::read_text);
        let qasm = self.read_required(object, loc, "qasm", Self::read_text);
        let includes = self.read_optional(
            object,
            loc,
            "includes",
            BTreeMap::new(),
            Self::read_includes,
        );
        let num_clbits = self.read_optional(object, loc, "num_clbits", None, Self::read_num_clbits);
        let metadata = self.read_optional(object, loc, "metadata", Map::new(), Self::read_metadata);
        let known = ["name", "qasm", "includes", "num_clbits", "metadata"];
        self.refuse_extra(object, loc, &known);
        Some(QasmCircuit {
            name: name?,
            qasm: qasm?,
            includes: includes?,
            num_clbits: num_clbits?,
            metadata: metadata?,
        })
    }

    /// The text of each file that a circuit includes, by the name it is included as
    fn read_includes(&mut self, loc: &[String], value: &Json) -> Option<BTreeMap<String, String>> {
        let Json::Object(entries) = value else {
            self.refuse(loc, "dict_type", "Input should be an object", value);
            return None;
        };
        let mut includes = BTreeMap::new();
        for (name, value) in entries {
            let text = self.read_text(&[loc, slice::from_ref(name)].concat(), value)?;
            includes.insert(name.clone(), text);
        }
        Some(includes)
    }

    /// The number of classical bits, which may be null
    fn read_num_clbits(&mut self, loc: &[String], value: &Json) -> Option<Option<u64>> {
        if *value == Json::Null {
            return Some(None);
        }
        let number = self.take_coerced(loc, value, to_int(value))?;
        if number < 0 {
            let message = "Input should be greater than or equal to 0";
            self.refuse(loc, "greater_than_equal", message, value);
            return None;
        }
        Some(Some(number.unsigned_abs()))
    }

    /// A circuit's metadata, which may be any object
    fn read_metadata(&mut self, loc: &[String], value: &Json) -> Option<Map<String, Value>> {
        let Json::Object(entries) = value else {
            self.refuse(loc, "dict_type", "Input should be an object", value);
            return None;
        };
        let mut metadata = Map::new();
        for (key, value) in entries {
            let value = serde_json::to_value(value).unwrap_or(Value::Null);
            metadata.insert(key.clone(), value);
        }
        Some(metadata)
    }

    /// The number of shots, above 0
    fn read_shots(&mut self, loc: &[String], value: &Json) -> Option<u64> {
        let shots = self.take_coerced(loc, value, to_int(value))?;
        if shots <= 0 {
            let message = "Input should be greater than 0";
            self.refuse(loc, "greater_than", message, value);
            return None;
        }
        Some(shots.unsigned_abs())
    }

    /// The measurement level, 0, 1 or 2
    fn read_meas_level(&mut self, loc: &[String], value: &Json) -> Option<i64> {
        let level = match value {
            Json::Int(digits) => digits.parse::<f64>().ok(),
            Json::Float(number) => Some(*number),
            Json::Bool(flag) => Some(f64::from(u8::from(*flag))),
            _ => None,
        };
        match level {
            Some(0.0) => Some(0),
            Some(1.0) => Some(1),
            Some(2.0) => Some(2),
            _ => {
                self.refuse(loc, "literal_error", "Input should be 0, 1 or 2", value);
                None
            }
        }
    }

    /// Whether each shot is returned, or their average, which is all there is of traces
    fn read_meas_return(&mut self, loc: &[String], value: &Json, is_raw: bool) -> Option<String> {
        match value {
            Json::Str(text) if text == "single" && is_raw => {
                let message = "Input should be 'avg' with a meas_level of 0";
                self.refuse(loc, "literal_error", message, value);
                None
            }
            Json::Str(text) if text == "single" || text == "avg" => Some(text.clone()),
            _ => {
                let message = "Input should be 'single' or 'avg'";
                self.refuse(loc, "literal_error", message, value);
                None
            }
        }
    }

    /// The entries of an object
    // the entries returned are those inside `value`, not a copy, hence `'v`
    fn read_object<'v>(
        &mut self,
        loc: &[String],
        value: &'v Json,
    ) -> Option<&'v IndexMap<String, Json>> {
        match value {
            Json::Object(entries) => Some(entries),
            _ => {
                self.refuse(loc, "model_type", "Input should be an object", value);
                None
            }
        }
    }

    /// The field's value, coerced, if the object has one that can be
    // `read` is one of the readers below, or a closure; generic over `T`, what it reads as
    fn read_required<T>(
        &mut self,
        object: &IndexMap<String, Json>,
        loc: &[String],
        name: &str,
        read: impl FnOnce(&mut Self, &[String], &Json) -> Option<T>,
    ) -> Option<T> {
        let loc = [loc, &[name.to_owned()]].concat();
        match object.get(name) {
            Some(value) => read(self, &loc, value),
            None => {
                let input = Json::Object(object.clone());
                self.refuse(&loc, "missing", "Field required", &input);
                None
            }
        }
    }

    /// The field's value, read, or the default where the object has none
    fn read_optional<T>(
        &mut self,
        object: &IndexMap<String, Json>,
        loc: &[String],
        name: &str,
        default: T,
        read: impl FnOnce(&mut Self, &[String], &Json) -> Option<T>,
    ) -> Option<T> {
        match object.get(name) {
            Some(value) => read(self, &[loc, &[name.to_owned()]].concat(), value),
            None => Some(default),
        }
    }

    /// A string
    fn read_text(&mut self, loc: &[String], value: &Json) -> Option<String> {
        self.take_coerced(loc, value, to_str(value))
    }

    /// A yes or a no
    fn read_flag(&mut self, loc: &[String], value: &Json) -> Option<bool> {
        self.take_coerced(loc, value, to_bool(value))
    }

    /// What a value was coerced to, noting why if it could not be
    fn take_coerced<T>(&mut self, loc: &[String], value: &Json, result: Coerced<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(refusal) => {
                self.add(loc, refusal, value);
                None
            }
        }
    }

    /// Refuses the object's fields that are none of the known
    fn refuse_extra(&mut self, object: &IndexMap<String, Json>, loc: &[String], known: &[&str]) {
        for (name, value) in object {
            if !known.contains(&name.as_str()) {
                let loc = [loc, std::slice::from_ref(name)].concat();
                self.refuse(
                    &loc,
                    "extra_forbidden",
                    "Extra inputs are not permitted",
                    value,
                );
            }
        }
    }

    /// Notes why the value at the place is refused
    fn refuse(&mut self, loc: &[String], kind: &'static str, message: &str, input: &Json) {
        let refusal = Refusal {
            kind,
            message: message.to_owned(),
            context: None,
        };
        self.add(loc, refusal, input);
    }

    /// Notes a refusal of the value at the place
    fn add(&mut self, loc: &[String], refusal: Refusal, input: &Json) {
        self.0.push(Error {
            refusal,
            loc: loc.to_vec(),
            input: truncate_repr(format_repr(input)),
            input_type: get_type_name(input),
        });
    }

    /// The errors as pydantic writes them
    fn format_errors(&self, model: &str) -> String {
        let count = self.0.len();
        let plural = if count == 1 { "" } else { "s" };
        let mut text = format!("{count} validation error{plural} for {model}");
        for error in &self.0 {
            if !error.loc.is_empty() {
                text += &format!("\n{}", error.loc.join("."));
            }
            let kind = error.refusal.kind;
            text += &format!(
                "\n  {} [type={kind}, input_value={}, input_type={}]\n    For further \
                 information visit https://errors.pydantic.dev/2.14/v/{kind}",
                error.refusal.message, error.input, error.input_type
            );
        }
        text
    }
}

/// Reads a file of JSON with the reader of its model, or gives pydantic's message of what is
/// wrong with it
fn read_file<T>(
    bytes: &[u8],
    model: &str,
    read: impl FnOnce(&mut Errors, &Json) -> Option<T>,
) -> Result<T, String> {
    let value = json::parse(bytes, Dialect::Pydantic).map_err(|error| {
        let (line, column) = error.line_and_column(bytes);
        format!(
            "1 validation error for {model}\n  Invalid JSON: {} at line {line} column \
             {column} [type=json_invalid, input_value={}, input_type=bytes]\n    For \
             further information visit https://errors.pydantic.dev/2.14/v/json_invalid",
            error.message,
            truncate_repr(format_bytes_repr(bytes))
        )
    })?;
    let mut errors = Errors::default();
    match read(&mut errors, &value) {
        Some(file) if errors.0.is_empty() => Ok(file),
        _ => Err(errors.format_errors(model)),
    }
}

/// The bytes as Python's `repr` writes them
fn format_bytes_repr(bytes: &[u8]) -> String {
    let quote = if bytes.contains(&b'\'') && !bytes.contains(&b'"') {
        '"'
    } else {
        '\''
    };
    let mut repr = format!("b{quote}");
    for byte in bytes {
        match *byte {
            b'\\' => repr += "\\\\",
            b'\n' => repr += "\\n",
            b'\r' => repr += "\\r",
            b'\t' => repr += "\\t",
            byte if byte as char == quote => {
                repr.push('\\');
                repr.push(quote);
            }
            0x20..0x7f => repr.push(*byte as char),
            byte => repr += &format!("\\x{byte:02x}"),
        }
    }
    repr.push(quote);
    repr
}

/// A repr cut in its middle, as pydantic cuts one too long to show
fn truncate_repr(repr: String) -> String {
    if repr.len() <= 50 {
        return repr;
    }
    let head = (0..=25).rev().find(|at| repr.is_char_boundary(*at));
    let tail = (repr.len() - 24..repr.len()).find(|at| repr.is_char_boundary(*at));
    format!(
        "{}...{}",
        &repr[..head.unwrap_or(0)],
        &repr[tail.unwrap_or(repr.len())..]
    )
}

/// The value as Python's `repr` writes it
fn format_repr(value: &Json) -> String {
    match value {
        Json::Null => "None".to_owned(),
        Json::Bool(true) => "True".to_owned(),
        Json::Bool(false) => "False".to_owned(),
        Json::Int(digits) => digits.clone(),
        Json::Float(number) => config::pyjson::float_repr(*number),
        Json::Str(text) => format_str_repr(text),
        Json::Array(items) => {
            let items: Vec<String> = items.iter().map(format_repr).collect();
            format!("[{}]", items.join(", "))
        }
        Json::Object(entries) => {
            let entries: Vec<String> = entries
                .iter()
                .map(|(key, value)| format!("{}: {}", format_str_repr(key), format_repr(value)))
                .collect();
            format!("{{{}}}", entries.join(", "))
        }
    }
}

/// The text as Python's `repr` writes a string
fn format_str_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut repr = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => repr += "\\\\",
            '\n' => repr += "\\n",
            '\r' => repr += "\\r",
            '\t' => repr += "\\t",
            c if c == quote => {
                repr.push('\\');
                repr.push(c);
            }
            c if (c as u32) < 0x20 || (0x7f..0xa1).contains(&(c as u32)) => {
                repr += &format!("\\x{:02x}", c as u32);
            }
            c if matches!(
                c,
                '\u{2028}' | '\u{2029}' | '\u{200b}'..='\u{200f}' | '\u{feff}'
            ) =>
            {
                repr += &format!("\\u{:04x}", c as u32);
            }
            c => repr.push(c),
        }
    }
    repr.push(quote);
    repr
}

/// The name Python gives the value's type
fn get_type_name(value: &Json) -> &'static str {
    match value {
        Json::Null => "NoneType",
        Json::Bool(_) => "bool",
        Json::Int(_) => "int",
        Json::Float(_) => "float",
        Json::Str(_) => "str",
        Json::Array(_) => "list",
        Json::Object(_) => "dict",
    }
}
