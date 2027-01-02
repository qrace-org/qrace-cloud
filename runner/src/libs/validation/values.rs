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

//! Values checked and coerced as pydantic does, and the errors it reports of them

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use indexmap::IndexMap;

use crate::libs::validation::json::Json;

/// seconds since 1970 beyond this, either side, are taken to be milliseconds
const MAX_EPOCH_SECONDS: f64 = 2e10;
/// the first float too large for a 64-bit integer
const TOO_LARGE_FOR_INT: f64 = 9.223_372_036_854_775e18;
/// the digits of a second's fraction that are kept: microseconds
const FRACTION_DIGITS: usize = 6;

/// One error of a request, as FastAPI lists it
#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    // `'static`: every kind is part of the program
    pub kind: &'static str,
    pub loc: Vec<Json>,
    pub message: String,
    pub input: Json,
    pub context: Option<Json>,
}

/// An error before its place and input are known
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub kind: &'static str,
    pub message: String,
    // `Box`: kept elsewhere, so that a refusal, which every coercion can return, stays small
    pub context: Option<(&'static str, Box<Json>)>,
}

/// What coercing a value gives: the value, or why pydantic refuses it
pub type Coerced<T> = Result<T, Refusal>;

/// A time read, with the offset it was given, if it was given one
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timestamp {
    pub local: NaiveDateTime,
    pub offset: Option<FixedOffset>,
}

impl Detail {
    /// An error of `kind` at `loc`, about `input`
    // `impl Into<String>`: the message may be given as a `&str` or a `String`
    pub fn new(kind: &'static str, loc: &[&str], message: impl Into<String>, input: Json) -> Self {
        Self {
            kind,
            loc: loc
                .iter()
                .map(|part| Json::Str((*part).to_owned()))
                .collect(),
            message: message.into(),
            input,
            context: None,
        }
    }

    /// The error with a context of one entry
    pub fn with_context(mut self, key: &str, value: Json) -> Self {
        self.context = Some(Json::Object(IndexMap::from([(key.to_owned(), value)])));
        self
    }

    /// The error of a field that is required and not there
    pub fn missing(loc: &[&str], input: Json) -> Self {
        Self::new("missing", loc, "Field required", input)
    }

    /// The error in FastAPI's order of keys
    pub fn to_json(&self) -> Json {
        let mut entries = IndexMap::from([
            ("type".to_owned(), Json::Str(self.kind.to_owned())),
            ("loc".to_owned(), Json::Array(self.loc.clone())),
            ("msg".to_owned(), Json::Str(self.message.clone())),
            ("input".to_owned(), self.input.clone()),
        ]);
        if let Some(context) = &self.context {
            entries.insert("ctx".to_owned(), context.clone());
        }
        Json::Object(entries)
    }
}

impl Refusal {
    /// The full error of this refusal of `input`, at `loc`
    pub fn at(self, loc: &[&str], input: Json) -> Detail {
        let detail = Detail::new(self.kind, loc, self.message, input);
        match self.context {
            Some((key, value)) => detail.with_context(key, *value),
            None => detail,
        }
    }

    /// A refusal of `kind` with no context
    pub(crate) fn new(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            context: None,
        }
    }
}

impl Timestamp {
    /// The time in UTC, one without an offset being UTC's already
    pub fn to_utc(self) -> DateTime<Utc> {
        let offset = match self.offset {
            Some(offset) => offset.local_minus_utc(),
            None => 0,
        };
        (self.local - chrono::Duration::seconds(offset.into())).and_utc()
    }
}

/// The value as text: only a string is one
pub fn to_str(value: &Json) -> Coerced<String> {
    match value {
        Json::Str(text) => Ok(text.clone()),
        _ => Err(Refusal::new(
            "string_type",
            "Input should be a valid string",
        )),
    }
}

/// An integer, one beyond 64 bits as the nearest that fits
pub fn to_int(value: &Json) -> Coerced<i64> {
    let digits = coerce_to_digits(value)?;
    let nearest = if digits.starts_with('-') {
        i64::MIN
    } else {
        i64::MAX
    };
    Ok(digits.parse().unwrap_or(nearest))
}

/// The value as a number
pub fn to_float(value: &Json) -> Coerced<f64> {
    match value {
        Json::Int(digits) => digits.parse().map_err(|_| refuse_float_type()),
        Json::Float(number) => Ok(*number),
        Json::Bool(flag) => Ok(f64::from(u8::from(*flag))),
        Json::Str(text) => parse_float_text(text),
        _ => Err(refuse_float_type()),
    }
}

/// The value as true or false
pub fn to_bool(value: &Json) -> Coerced<bool> {
    let parsed = match value {
        Json::Bool(flag) => Some(*flag),
        Json::Int(digits) => parse_bool_digits(digits),
        Json::Float(number) if number.fract() == 0.0 => parse_bool_number(*number),
        Json::Str(text) => parse_bool_word(text),
        _ => return Err(Refusal::new("bool_type", "Input should be a valid boolean")),
    };
    match parsed {
        Some(flag) => Ok(flag),
        None => Err(Refusal::new(
            "bool_parsing",
            "Input should be a valid boolean, unable to interpret input",
        )),
    }
}

/// The value as a time, written out or in seconds or milliseconds since 1970
pub fn to_datetime(value: &Json) -> Coerced<Timestamp> {
    match value {
        Json::Str(text) => parse_datetime(text).map_err(refuse_datetime),
        Json::Int(digits) => coerce_epoch(digits.parse().unwrap_or(f64::INFINITY)),
        Json::Float(number) => coerce_epoch(*number),
        _ => Err(Refusal::new(
            "datetime_type",
            "Input should be a valid datetime",
        )),
    }
}

/// A time as Python's `str` writes an aware datetime in UTC
pub fn python_time(time: DateTime<Utc>) -> String {
    format!("{}+00:00", python_naive_time(time))
}

/// A time as Python's `str` writes a naive datetime
pub fn python_naive_time(time: DateTime<Utc>) -> String {
    let naive = time.naive_utc();
    let whole = naive.format("%Y-%m-%d %H:%M:%S");
    match time.timestamp_subsec_micros() {
        0 => whole.to_string(),
        micros => format!("{whole}.{micros:06}"),
    }
}

/// The digits of an integer of any size
fn coerce_to_digits(value: &Json) -> Coerced<String> {
    match value {
        Json::Int(digits) => Ok(digits.clone()),
        Json::Bool(flag) => Ok(u8::from(*flag).to_string()),
        Json::Float(number) => coerce_float_to_digits(*number),
        Json::Str(text) => parse_int_text(text),
        _ => Err(Refusal::new("int_type", "Input should be a valid integer")),
    }
}

/// The digits of a float that is a whole number of 64 bits
fn coerce_float_to_digits(number: f64) -> Coerced<String> {
    if !number.is_finite() {
        return Err(Refusal::new(
            "finite_number",
            "Input should be a finite number",
        ));
    }
    if number.fract() != 0.0 {
        return Err(Refusal::new(
            "int_from_float",
            "Input should be a valid integer, got a number with a fractional part",
        ));
    }
    if number.abs() >= TOO_LARGE_FOR_INT {
        return Err(Refusal::new(
            "int_parsing_size",
            "Unable to parse input string as an integer, exceeded maximum size",
        ));
    }
    Ok((number as i64).to_string())
}

/// The sign and digits of an integer written as text, which may have a fraction of zeros
fn parse_int_text(text: &str) -> Coerced<String> {
    match find_int_digits(text) {
        Some(digits) => Ok(digits),
        None => Err(Refusal::new(
            "int_parsing",
            "Input should be a valid integer, unable to parse string as an integer",
        )),
    }
}

/// The sign and digits of the integer the text writes, if it writes one
fn find_int_digits(raw: &str) -> Option<String> {
    let digits = remove_underscores(raw.trim())?;
    let whole = match digits.split_once('.') {
        Some((whole, fraction)) if fraction.bytes().all(|byte| byte == b'0') => whole,
        Some(_) => return None,
        None => &digits,
    };
    let unsigned = whole.strip_prefix(['+', '-']).unwrap_or(whole);
    if unsigned.is_empty() || !unsigned.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(whole.trim_start_matches('+').to_owned())
}

/// The text without the underscores allowed between digits, if it has no others
fn remove_underscores(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut kept = String::new();
    for (index, c) in raw.char_indices() {
        if c != '_' {
            kept.push(c);
        } else if !is_between_digits(bytes, index) {
            return None;
        }
    }
    Some(kept)
}

/// Whether the byte at `index` has a digit on each side
fn is_between_digits(bytes: &[u8], index: usize) -> bool {
    index > 0
        && bytes[index - 1].is_ascii_digit()
        && bytes.get(index + 1).is_some_and(u8::is_ascii_digit)
}

/// The number the text writes
fn parse_float_text(text: &str) -> Coerced<f64> {
    if let Some(digits) = remove_underscores(text.trim())
        && let Ok(number) = digits.parse()
    {
        return Ok(number);
    }
    Err(Refusal::new(
        "float_parsing",
        "Input should be a valid number, unable to parse string as a number",
    ))
}

/// The refusal of a value that is no number
fn refuse_float_type() -> Refusal {
    Refusal::new("float_type", "Input should be a valid number")
}

/// The truth value of an integer's digits: 0 or 1
fn parse_bool_digits(digits: &str) -> Option<bool> {
    match digits {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

/// The truth value of a number: 0 or 1
fn parse_bool_number(number: f64) -> Option<bool> {
    if number == 0.0 {
        return Some(false);
    }
    if number == 1.0 {
        return Some(true);
    }
    None
}

/// The truth value of one of the words pydantic takes, in either case
fn parse_bool_word(word: &str) -> Option<bool> {
    match word.to_ascii_lowercase().as_str() {
        "1" | "on" | "t" | "true" | "y" | "yes" => Some(true),
        "0" | "off" | "f" | "false" | "n" | "no" => Some(false),
        _ => None,
    }
}

/// The time a written text gives, or why it gives none
fn parse_datetime(text: &str) -> Result<Timestamp, &'static str> {
    if let Some(time) = parse_epoch_text(text) {
        return Ok(time);
    }
    let bytes = text.as_bytes();
    let day = parse_date(bytes)?;
    if bytes.len() == 10 {
        return Ok(Timestamp {
            local: day.and_time(NaiveTime::MIN),
            offset: None,
        });
    }
    let time = match bytes[10] {
        b'T' | b't' | b' ' | b'_' => parse_zoned_time(&bytes[11..]),
        _ => None,
    };
    match time {
        Some((time, offset)) => Ok(Timestamp {
            local: day.and_time(time),
            offset,
        }),
        None => Err("unexpected extra characters at the end of the input"),
    }
}

/// The time of a text that is a number, counted from 1970
fn parse_epoch_text(text: &str) -> Option<Timestamp> {
    if !is_number(text) {
        return None;
    }
    let number = text.parse().ok()?;
    find_epoch_time(number)
}

/// Whether the text reads as a number: digits, after a sign at most
fn is_number(text: &str) -> bool {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    unsigned.starts_with(|c: char| c.is_ascii_digit())
        && unsigned
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-'))
}

/// The time of a number counted from 1970, or why there is none
fn coerce_epoch(number: f64) -> Coerced<Timestamp> {
    match find_epoch_time(number) {
        Some(time) => Ok(time),
        None => Err(refuse_datetime("input is too large")),
    }
}

/// The time of seconds since 1970, or of milliseconds, as a large number is taken to be
fn find_epoch_time(number: f64) -> Option<Timestamp> {
    let seconds = if number.abs() > MAX_EPOCH_SECONDS {
        number / 1000.0
    } else {
        number
    };
    if !seconds.is_finite() {
        return None;
    }
    let time = Utc
        .timestamp_micros((seconds * 1e6).round() as i64)
        .single()?;
    Some(Timestamp {
        local: time.naive_utc(),
        offset: FixedOffset::east_opt(0),
    })
}

/// The refusal of a value that gives no time, for `reason`
fn refuse_datetime(reason: &str) -> Refusal {
    Refusal {
        kind: "datetime_from_date_parsing",
        message: format!("Input should be a valid datetime or date, {reason}"),
        context: Some(("error", Box::new(Json::Str(reason.to_owned())))),
    }
}

/// The date that a text starts with, or why it has none
fn parse_date(text: &[u8]) -> Result<NaiveDate, &'static str> {
    if text.len() < 10 {
        return Err("input is too short");
    }
    let year = parse_digits(text, 0, 4).ok_or("invalid character in year")?;
    if text[4] != b'-' {
        return Err("invalid date separator, expected `-`");
    }
    let month = parse_digits(text, 5, 2).ok_or("invalid character in month")?;
    if text[7] != b'-' {
        return Err("invalid date separator, expected `-`");
    }
    let day = parse_digits(text, 8, 2).ok_or("invalid character in day")?;
    if !(1..=12).contains(&month) {
        return Err("month value is outside expected range of 1-12");
    }
    NaiveDate::from_ymd_opt(year as i32, month, day).ok_or("day value is outside expected range")
}

/// The time of day after a date and its separator, with its offset if it has one
fn parse_zoned_time(text: &[u8]) -> Option<(NaiveTime, Option<FixedOffset>)> {
    let hour = parse_digits(text, 0, 2)?;
    if text.get(2) != Some(&b':') {
        return None;
    }
    let minute = parse_digits(text, 3, 2)?;
    let (second, micros, end) = parse_seconds(text, 5)?;
    let time = NaiveTime::from_hms_micro_opt(hour, minute, second, micros)?;
    let offset = match &text[end..] {
        [] => None,
        [b'Z' | b'z'] => FixedOffset::east_opt(0),
        written => Some(parse_offset(written)?),
    };
    Some((time, offset))
}

/// The seconds written from `at`, 0 if none are, their microseconds, and where they end
fn parse_seconds(text: &[u8], at: usize) -> Option<(u32, u32, usize)> {
    if text.get(at) != Some(&b':') {
        return Some((0, 0, at));
    }
    let second = parse_digits(text, at + 1, 2)?;
    let after = at + 3;
    if !matches!(text.get(after), Some(b'.' | b',')) {
        return Some((second, 0, after));
    }
    let (micros, end) = parse_fraction(text, after + 1)?;
    Some((second, micros, end))
}

/// The microseconds of the fraction's digits from `start`, of which there is at least one,
/// and where they end
fn parse_fraction(text: &[u8], start: usize) -> Option<(u32, usize)> {
    let mut micros = 0;
    let mut at = start;
    while text.get(at).is_some_and(u8::is_ascii_digit) {
        if at - start < FRACTION_DIGITS {
            micros = micros * 10 + u32::from(text[at] - b'0');
        }
        at += 1;
    }
    if at == start {
        return None;
    }
    micros *= 10_u32.pow(FRACTION_DIGITS.saturating_sub(at - start) as u32);
    Some((micros, at))
}

/// The offset written as `+HHMM` or `+HH:MM`, or none for text that is no offset
fn parse_offset(written: &[u8]) -> Option<FixedOffset> {
    let (sign, rest) = match written {
        [b'+', rest @ ..] => (1, rest),
        [b'-', rest @ ..] => (-1, rest),
        // the minus sign
        [0xe2, 0x88, 0x92, rest @ ..] => (-1, rest),
        _ => return None,
    };
    let hours = parse_digits(rest, 0, 2)?;
    let minutes = match rest.len() {
        4 => parse_digits(rest, 2, 2)?,
        5 if rest[2] == b':' => parse_digits(rest, 3, 2)?,
        _ => return None,
    };
    if hours > 23 || minutes > 59 {
        return None;
    }
    FixedOffset::east_opt(sign * (hours * 3600 + minutes * 60) as i32)
}

/// The number of `count` digits from `from`, if they are all digits
fn parse_digits(text: &[u8], from: usize, count: usize) -> Option<u32> {
    let digits = text.get(from..from + count)?;
    let mut number = 0;
    for byte in digits {
        if !byte.is_ascii_digit() {
            return None;
        }
        number = number * 10 + u32::from(byte - b'0');
    }
    Some(number)
}
