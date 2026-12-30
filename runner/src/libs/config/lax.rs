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

//! The strings pydantic takes as numbers, booleans and times

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use indexmap::IndexMap;
use serde_json::{Map, Value};

use crate::libs::config::instruments::NOT_A_STRING;
use crate::libs::config::{ErrorDetail, Loc};

/// A number, as Python reads one
pub(crate) fn parse_float(raw: &str) -> Option<f64> {
    without_underscores(raw.trim())?.parse().ok()
}

/// An integer, which may be written with a fraction of zeros
pub(crate) fn parse_int(raw: &str) -> Option<i64> {
    let digits = without_underscores(raw.trim())?;
    let whole = match digits.split_once('.') {
        Some((whole, fraction)) if fraction.bytes().all(|byte| byte == b'0') => whole,
        Some(_) => return None,
        None => &digits,
    };
    whole.parse().ok()
}

/// A yes or no, in any of the words pydantic takes
pub(crate) fn parse_bool(raw: &str) -> Option<bool> {
    match raw.to_ascii_lowercase().as_str() {
        "1" | "on" | "t" | "true" | "y" | "yes" => Some(true),
        "0" | "off" | "f" | "false" | "n" | "no" => Some(false),
        _ => None,
    }
}

/// An ISO 8601 date or time, or seconds since 1970; a time without an offset is UTC's
pub(crate) fn parse_datetime(raw: &str) -> Result<DateTime<FixedOffset>, &'static str> {
    if let Ok(time) = DateTime::parse_from_rfc3339(&raw.replacen(' ', "T", 1)) {
        return Ok(time);
    }
    if let Some(time) = parse_date_time(raw) {
        return Ok(time);
    }
    if let Ok(date) = NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
        return Ok(assume_utc(date.and_time(NaiveTime::MIN)));
    }
    if let Some(time) = parse_epoch(raw) {
        return Ok(time);
    }
    Err(if raw.len() < 10 {
        "input is too short"
    } else {
        "invalid datetime"
    })
}

/// The time as one of UTC's
fn assume_utc(naive: NaiveDateTime) -> DateTime<FixedOffset> {
    Utc.from_utc_datetime(&naive).fixed_offset()
}

/// The date and time, in the forms that RFC 3339's parser does not take
fn parse_date_time(raw: &str) -> Option<DateTime<FixedOffset>> {
    for format in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        let normalised = raw.replacen([' ', 't', '_'], "T", 1);
        if let Ok(naive) = NaiveDateTime::parse_from_str(&normalised, format) {
            return Some(assume_utc(naive));
        }
        if let Some(zulu) = normalised.strip_suffix(['Z', 'z'])
            && let Ok(naive) = NaiveDateTime::parse_from_str(zulu, format)
        {
            return Some(assume_utc(naive));
        }
        if let Ok(time) = DateTime::parse_from_str(&normalised, &format!("{format}%#z")) {
            return Some(time);
        }
    }
    None
}

/// The time of a number of seconds since 1970
fn parse_epoch(raw: &str) -> Option<DateTime<FixedOffset>> {
    let seconds = parse_float(raw)?;
    if !seconds.is_finite() {
        return None;
    }
    let time = Utc.timestamp_micros((seconds * 1e6) as i64).single()?;
    Some(time.fixed_offset())
}

/// A coercion's result, or pydantic's error type and message
pub(crate) type Coerced<T> = Result<T, (&'static str, String)>;

/// The error of a value that cannot be coerced
fn refuse<T>(kind: &'static str, msg: &str) -> Coerced<T> {
    Err((kind, msg.to_owned()))
}

/// A string, which nothing else is taken as
pub(crate) fn to_str(value: &Value) -> Coerced<String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        _ => refuse("string_type", "Input should be a valid string"),
    }
}

/// A number, also from a boolean or a string
pub(crate) fn to_float(value: &Value) -> Coerced<f64> {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(float) => Ok(float),
            None => refuse("float_type", "Input should be a valid number"),
        },
        Value::Bool(flag) => Ok(f64::from(u8::from(*flag))),
        Value::String(text) => match parse_float(text) {
            Some(float) => Ok(float),
            None => refuse(
                "float_parsing",
                "Input should be a valid number, unable to parse string as a number",
            ),
        },
        _ => refuse("float_type", "Input should be a valid number"),
    }
}

/// A whole number, also from a boolean or a string
pub(crate) fn to_int(value: &Value) -> Coerced<i64> {
    match value {
        Value::Number(number) => match number.as_i64() {
            Some(integer) => Ok(integer),
            None => match number.as_f64() {
                Some(float) if float.fract() == 0.0 && float.abs() < 9e18 => Ok(float as i64),
                _ => refuse(
                    "int_from_float",
                    "Input should be a valid integer, got a number with a fractional part",
                ),
            },
        },
        Value::Bool(flag) => Ok(i64::from(*flag)),
        Value::String(text) => match parse_int(text) {
            Some(integer) => Ok(integer),
            None => refuse(
                "int_parsing",
                "Input should be a valid integer, unable to parse string as an integer",
            ),
        },
        _ => refuse("int_type", "Input should be a valid integer"),
    }
}

/// A boolean, also from 0, 1 or a word for one
pub(crate) fn to_bool(value: &Value) -> Coerced<bool> {
    let parsed = match value {
        Value::Bool(flag) => Some(*flag),
        Value::Number(number) => match number.as_f64() {
            Some(0.0) => Some(false),
            Some(1.0) => Some(true),
            _ => None,
        },
        Value::String(text) => parse_bool(text),
        _ => None,
    };
    match parsed {
        Some(flag) => Ok(flag),
        None => refuse(
            "bool_parsing",
            "Input should be a valid boolean, unable to interpret input",
        ),
    }
}

/// The fields of one table being validated, which collects what is invalid in them
// two lifetimes: `'v` of the values it reads, which outlive it, and `'e` of the borrow of
// the list its errors go to
pub(crate) struct Fields<'v, 'e> {
    table: Option<&'v Map<String, Value>>,
    loc: Vec<Loc>,
    errors: &'e mut Vec<ErrorDetail>,
}

impl<'v, 'e> Fields<'v, 'e> {
    /// The fields of the value at the place, which must be a table
    pub(crate) fn new(value: &'v Value, loc: Vec<Loc>, errors: &'e mut Vec<ErrorDetail>) -> Self {
        let mut fields = Self {
            table: value.as_object(),
            loc,
            errors,
        };
        if fields.table.is_none() {
            let loc = fields.loc.clone();
            fields.push_error(
                loc,
                "model_type",
                "Input should be a valid dictionary".to_owned(),
                Some(value),
            );
        }
        fields
    }

    /// The field's value as given
    pub(crate) fn get(&self, name: &str) -> Option<&'v Value> {
        self.table?.get(name)
    }

    /// The place of the field
    fn get_location(&self, name: &str) -> Vec<Loc> {
        let mut loc = self.loc.clone();
        loc.push(name.into());
        loc
    }

    /// Notes an invalid value at the place
    fn push_error(
        &mut self,
        loc: Vec<Loc>,
        kind: &'static str,
        msg: String,
        input: Option<&Value>,
    ) {
        self.errors.push(ErrorDetail {
            kind,
            loc,
            msg,
            input: input.cloned(),
        });
    }

    /// Notes that the field's value is invalid
    pub(crate) fn note_failure(&mut self, name: &str, kind: &'static str, msg: String) {
        let (loc, input) = (self.get_location(name), self.get(name));
        self.push_error(loc, kind, msg, input);
    }

    /// Notes why a model refuses the field's value
    pub(crate) fn note_value_error(&mut self, name: &str, message: impl std::fmt::Display) {
        self.note_failure(name, "value_error", format!("Value error, {message}"));
    }

    /// The field's value, coerced; none where it is missing or invalid
    // `T` is whatever the value is coerced to, and `FnOnce` a coercion that is called once
    pub(crate) fn read_optional<T>(
        &mut self,
        name: &str,
        coerce: impl FnOnce(&Value) -> Coerced<T>,
    ) -> Option<T> {
        let value = self.get(name)?;
        match coerce(value) {
            Ok(value) => Some(value),
            Err((kind, msg)) => {
                self.note_failure(name, kind, msg);
                None
            }
        }
    }

    /// The field's value, coerced, which must be there
    pub(crate) fn read_required<T>(
        &mut self,
        name: &str,
        coerce: impl FnOnce(&Value) -> Coerced<T>,
    ) -> Option<T> {
        if self.table.is_some() && self.get(name).is_none() {
            let loc = self.get_location(name);
            self.push_error(loc, "missing", "Field required".to_owned(), None);
        }
        self.read_optional(name, coerce)
    }

    /// As [`Fields::read_optional`], null being none
    fn read_nullable<T>(
        &mut self,
        name: &str,
        coerce: impl FnOnce(&Value) -> Coerced<T>,
    ) -> Option<T> {
        if self.get(name)?.is_null() {
            return None;
        }
        self.read_optional(name, coerce)
    }

    /// A string that must be there
    pub(crate) fn read_required_str(&mut self, name: &str) -> Option<String> {
        self.read_required(name, to_str)
    }

    /// A string, if one is given
    pub(crate) fn read_optional_str(&mut self, name: &str) -> Option<String> {
        self.read_nullable(name, to_str)
    }

    /// A boolean, if one is given
    pub(crate) fn read_optional_bool(&mut self, name: &str) -> Option<bool> {
        self.read_nullable(name, to_bool)
    }

    /// A number, or the default
    pub(crate) fn read_float_or(&mut self, name: &str, default: f64) -> f64 {
        self.read_optional(name, to_float).unwrap_or(default)
    }

    /// A boolean, or the default
    pub(crate) fn read_bool_or(&mut self, name: &str, default: bool) -> bool {
        self.read_optional(name, to_bool).unwrap_or(default)
    }

    /// A string, or the default
    pub(crate) fn read_str_or(&mut self, name: &str, default: &str) -> String {
        self.read_optional(name, to_str)
            .unwrap_or_else(|| default.to_owned())
    }

    /// Fails each key that is none of the known
    pub(crate) fn refuse_extra(&mut self, known: &[&str]) {
        let Some(table) = self.table else { return };
        for (key, value) in table {
            if !known.contains(&key.as_str()) {
                let loc = self.get_location(key);
                let msg = "Extra inputs are not permitted".to_owned();
                self.push_error(loc, "extra_forbidden", msg, Some(value));
            }
        }
    }

    /// The keys that are none of the known, and their values
    pub(crate) fn collect_others(&self, known: &[&str]) -> Map<String, Value> {
        let mut others = Map::new();
        if let Some(table) = self.table {
            for (key, value) in table {
                if !known.contains(&key.as_str()) {
                    others.insert(key.clone(), value.clone());
                }
            }
        }
        others
    }

    /// Reads each value of the field's table; none where the field is missing or null
    pub(crate) fn read_optional_table<T>(
        &mut self,
        name: &str,
        mut read: impl FnMut(&mut Fields<'v, '_>, &str) -> T,
    ) -> Option<IndexMap<String, T>> {
        self.read_optional_map(name, |value, loc, errors, key| {
            Some(read(&mut Fields::new(value, loc, errors), key))
        })
    }

    /// Coerces each value of the field's table, keyed by strings
    // `FnMut`: a reader called for each entry, which may keep state between them
    pub(crate) fn read_optional_map<T>(
        &mut self,
        name: &str,
        mut read: impl FnMut(&'v Value, Vec<Loc>, &mut Vec<ErrorDetail>, &str) -> Option<T>,
    ) -> Option<IndexMap<String, T>> {
        let value = self.get(name)?;
        if value.is_null() {
            return None;
        }
        let Some(table) = value.as_object() else {
            self.note_failure(
                name,
                "dict_type",
                "Input should be a valid dictionary".to_owned(),
            );
            return None;
        };
        let loc = self.get_location(name);
        let mut result = IndexMap::new();
        for (key, value) in table {
            let mut loc = loc.clone();
            loc.push(key.as_str().into());
            if key.starts_with(NOT_A_STRING) {
                let msg = "Input should be a valid string".to_owned();
                loc.push("[key]".into());
                self.push_error(loc, "string_type", msg, None);
                continue;
            }
            if let Some(read) = read(value, loc, self.errors, key) {
                result.insert(key.clone(), read);
            }
        }
        Some(result)
    }

    /// Coerces each item of the field's list
    pub(crate) fn read_optional_list<T>(
        &mut self,
        name: &str,
        mut read: impl FnMut(&'v Value, Vec<Loc>, &mut Vec<ErrorDetail>) -> Option<T>,
    ) -> Option<Vec<T>> {
        let value = self.get(name)?;
        let Some(items) = value.as_array() else {
            self.note_failure(name, "list_type", "Input should be a valid list".to_owned());
            return None;
        };
        let loc = self.get_location(name);
        let mut result = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let mut loc = loc.clone();
            loc.push(index.into());
            if let Some(read) = read(item, loc, self.errors) {
                result.push(read);
            }
        }
        Some(result)
    }
}

/// Coerces a value at a place, keeping its error
pub(crate) fn coerce_at<T>(
    value: &Value,
    loc: Vec<Loc>,
    errors: &mut Vec<ErrorDetail>,
    coerce: impl FnOnce(&Value) -> Coerced<T>,
) -> Option<T> {
    match coerce(value) {
        Ok(value) => Some(value),
        Err((kind, msg)) => {
            errors.push(ErrorDetail {
                kind,
                loc,
                msg,
                input: Some(value.clone()),
            });
            None
        }
    }
}

/// The digits without the underscores Python allows between them
fn without_underscores(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let between_digits = |index: usize| {
        index > 0
            && bytes[index - 1].is_ascii_digit()
            && bytes.get(index + 1).is_some_and(u8::is_ascii_digit)
    };
    let mut digits = String::new();
    for (index, c) in raw.char_indices() {
        if c != '_' {
            digits.push(c);
        } else if !between_digits(index) {
            return None;
        }
    }
    Some(digits)
}
