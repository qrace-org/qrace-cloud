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

//! JSON read as the Python backend reads it, with the errors it reports: those of
//! Python's `json.loads` for a request's body, and those of pydantic's parser for a job
//! file
//!
//! Both take `NaN` and `Infinity`, and integers of any size.

use indexmap::IndexMap;
use serde::{Serialize, Serializer};

/// how deep Python's parser lets arrays and objects nest
const PYTHON_MAX_DEPTH: usize = 500;
/// how deep pydantic's parser lets arrays and objects nest
const PYDANTIC_MAX_DEPTH: usize = 200;
const TOO_DEEP: &str = "recursion limit exceeded";
const CONTROL: &str = "control character (\\u0000-\\u001F) found while parsing a string";
const EOF_IN_VALUE: &str = "EOF while parsing a value";
const EOF_IN_STRING: &str = "EOF while parsing a string";
const EOF_IN_LIST: &str = "EOF while parsing a list";
const EOF_IN_OBJECT: &str = "EOF while parsing an object";
const NO_KEY: &str = "Expecting property name enclosed in double quotes";

/// A JSON value
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// an integer, as written
    Int(String),
    Float(f64),
    Str(String),
    Array(Vec<Json>),
    /// a key given twice keeps the last of its values
    Object(IndexMap<String, Json>),
}

/// Whose errors to report
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// Python's `json.loads`
    Python,
    /// pydantic's parser
    Pydantic,
}

/// Why bytes are not a JSON value
#[derive(Debug, Clone, PartialEq)]
pub struct JsonError {
    // `'static`: every message is part of the program
    pub message: &'static str,
    /// the byte the error is at
    pub position: usize,
}

/// The bytes being read, how far they are read and how deep the value is
// `'a`: the parser borrows the bytes it reads rather than copying them
struct Parser<'a> {
    bytes: &'a [u8],
    position: usize,
    depth: usize,
    dialect: Dialect,
}

type Parsed<T> = Result<T, JsonError>;

/// Reads the whole of the bytes as one JSON value
pub fn parse(bytes: &[u8], dialect: Dialect) -> Result<Json, JsonError> {
    let mut parser = Parser {
        bytes,
        position: 0,
        depth: 0,
        dialect,
    };
    parser.skip_space();
    let value = parser.read_value()?;
    parser.read_end()?;
    Ok(value)
}

impl JsonError {
    /// Whether the value was nested too deeply to read
    pub fn is_too_deep(&self) -> bool {
        self.message == TOO_DEEP
    }

    /// The line, from 1, and column of the error, as pydantic's parser counts them
    pub fn line_and_column(&self, bytes: &[u8]) -> (usize, usize) {
        let before = &bytes[..self.position.min(bytes.len())];
        let line = 1 + before.iter().filter(|byte| **byte == b'\n').count();
        let line_start = match before.iter().rposition(|byte| *byte == b'\n') {
            Some(newline) => newline + 1,
            None => 0,
        };
        let on_byte = usize::from(self.position < bytes.len());
        (line, before.len() - line_start + on_byte)
    }
}

impl Json {
    /// The value without the nulls its objects hold
    pub fn without_nulls(self) -> Self {
        match self {
            Self::Array(items) => Self::Array(items.into_iter().map(Self::without_nulls).collect()),
            Self::Object(entries) => {
                let mut kept = IndexMap::new();
                for (key, value) in entries {
                    if value != Self::Null {
                        kept.insert(key, value.without_nulls());
                    }
                }
                Self::Object(kept)
            }
            value => value,
        }
    }

    /// Whether a float in the value is not finite, which `json.dumps` cannot write into
    /// an answer
    pub fn has_non_finite(&self) -> bool {
        match self {
            Self::Float(number) => !number.is_finite(),
            Self::Array(items) => items.iter().any(Self::has_non_finite),
            Self::Object(entries) => entries.values().any(Self::has_non_finite),
            _ => false,
        }
    }
}

// `Serialize` is how serde writes a value out: as JSON, in the backend.
impl Serialize for Json {
    /// Writes the value, an object in the order of its keys
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Bool(flag) => serializer.serialize_bool(*flag),
            Self::Int(text) => serialize_int(text, serializer),
            Self::Float(number) => serializer.serialize_f64(*number),
            Self::Str(text) => serializer.serialize_str(text),
            Self::Array(items) => serializer.collect_seq(items),
            Self::Object(entries) => serializer.collect_map(entries),
        }
    }
}

impl Parser<'_> {
    /// Reads the value that starts at the next byte
    fn read_value(&mut self) -> Parsed<Json> {
        match self.peek() {
            Some(b'{' | b'[') => self.read_nested(),
            Some(b'"') => Ok(Json::Str(self.read_string()?)),
            Some(b'n') => self.read_literal("null", Json::Null),
            Some(b't') => self.read_literal("true", Json::Bool(true)),
            Some(b'f') => self.read_literal("false", Json::Bool(false)),
            Some(b'N') => self.read_literal("NaN", Json::Float(f64::NAN)),
            Some(b'I') => self.read_literal("Infinity", Json::Float(f64::INFINITY)),
            Some(b'-') if self.bytes.get(self.position + 1) == Some(&b'I') => {
                self.position += 1;
                self.read_literal("Infinity", Json::Float(f64::NEG_INFINITY))
            }
            Some(b'-' | b'0'..=b'9') => self.read_number(),
            _ => self.fail_without_value(),
        }
    }

    /// Reads an object or an array, one level deeper
    fn read_nested(&mut self) -> Parsed<Json> {
        let limit = match self.dialect {
            Dialect::Python => PYTHON_MAX_DEPTH,
            Dialect::Pydantic => PYDANTIC_MAX_DEPTH,
        };
        if self.depth == limit {
            return self.fail_at(self.position, TOO_DEEP);
        }
        self.depth += 1;
        let value = match self.peek() {
            Some(b'{') => self.read_object(),
            _ => self.read_array(),
        };
        self.depth -= 1;
        value
    }

    /// Reads an object, from its `{`
    fn read_object(&mut self) -> Parsed<Json> {
        self.position += 1;
        let mut entries = IndexMap::new();
        self.skip_space();
        if self.peek() == Some(b'}') {
            self.position += 1;
            return Ok(Json::Object(entries));
        }
        loop {
            let (key, value) = self.read_entry()?;
            entries.insert(key, value);
            if !self.read_object_comma()? {
                break;
            }
        }
        self.position += 1;
        Ok(Json::Object(entries))
    }

    /// Reads a key, its `:` and its value
    fn read_entry(&mut self) -> Parsed<(String, Json)> {
        if self.peek() != Some(b'"') {
            return self.fail_expecting(NO_KEY, "key must be a string", EOF_IN_OBJECT);
        }
        let key = self.read_string()?;
        self.read_colon()?;
        let value = self.read_value()?;
        Ok((key, value))
    }

    /// Reads a `:` and the space around it
    fn read_colon(&mut self) -> Parsed<()> {
        self.skip_space();
        if self.peek() != Some(b':') {
            return self.fail_expecting("Expecting ':' delimiter", "expected `:`", EOF_IN_OBJECT);
        }
        self.position += 1;
        self.skip_space();
        Ok(())
    }

    /// Reads what follows an object's entry, and gets whether it is a comma, with another
    /// entry after it
    fn read_object_comma(&mut self) -> Parsed<bool> {
        self.skip_space();
        match self.peek() {
            Some(b'}') => Ok(false),
            Some(b',') => {
                self.read_comma(b'}', "Illegal trailing comma before end of object")?;
                if self.peek().is_none() && self.dialect == Dialect::Pydantic {
                    return self.fail_at(self.position, EOF_IN_VALUE);
                }
                Ok(true)
            }
            _ => self.fail_expecting(
                "Expecting ',' delimiter",
                "expected `,` or `}`",
                EOF_IN_OBJECT,
            ),
        }
    }

    /// Reads an array, from its `[`
    fn read_array(&mut self) -> Parsed<Json> {
        self.position += 1;
        let mut items = Vec::new();
        self.skip_space();
        if self.peek() == Some(b']') {
            self.position += 1;
            return Ok(Json::Array(items));
        }
        if self.peek().is_none() && self.dialect == Dialect::Pydantic {
            return self.fail_at(self.position, EOF_IN_LIST);
        }
        loop {
            items.push(self.read_value()?);
            if !self.read_array_comma()? {
                break;
            }
        }
        self.position += 1;
        Ok(Json::Array(items))
    }

    /// Reads what follows an array's item, and gets whether it is a comma, with another
    /// item after it
    fn read_array_comma(&mut self) -> Parsed<bool> {
        self.skip_space();
        match self.peek() {
            Some(b']') => Ok(false),
            Some(b',') => {
                self.read_comma(b']', "Illegal trailing comma before end of array")?;
                Ok(true)
            }
            _ => self.fail_expecting(
                "Expecting ',' delimiter",
                "expected `,` or `]`",
                EOF_IN_LIST,
            ),
        }
    }

    /// Reads a comma and the space after it, refusing one that `closing` follows, with
    /// `python_message` in Python's words
    fn read_comma(&mut self, closing: u8, python_message: &'static str) -> Parsed<()> {
        let comma = self.position;
        self.position += 1;
        self.skip_space();
        if self.peek() != Some(closing) {
            return Ok(());
        }
        match self.dialect {
            Dialect::Python => self.fail_at(comma, python_message),
            Dialect::Pydantic => self.fail_at(self.position, "trailing comma"),
        }
    }

    /// Reads a string, from its `"`
    fn read_string(&mut self) -> Parsed<String> {
        let quote = self.position;
        self.position += 1;
        let mut text = Vec::new();
        loop {
            let Some(byte) = self.peek() else {
                return self.fail_unterminated(quote);
            };
            match byte {
                b'"' => break,
                b'\\' => {
                    let c = self.read_escape(quote)?;
                    text.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
                0..0x20 => return self.fail_at_control_character(),
                _ => {
                    text.push(byte);
                    self.position += 1;
                }
            }
        }
        self.position += 1;
        self.decode_string(text, quote)
    }

    /// The character of the escape at the backslash, in the string that opens at `quote`
    fn read_escape(&mut self, quote: usize) -> Parsed<char> {
        let backslash = self.position;
        self.position += 1;
        let Some(letter) = self.peek() else {
            return self.fail_unterminated(quote);
        };
        self.position += 1;
        match letter {
            b'"' | b'\\' | b'/' => Ok(letter as char),
            b'b' => Ok('\u{8}'),
            b'f' => Ok('\u{c}'),
            b'n' => Ok('\n'),
            b'r' => Ok('\r'),
            b't' => Ok('\t'),
            b'u' => self.read_unicode(),
            _ => match self.dialect {
                Dialect::Python => self.fail_at(backslash, "Invalid \\escape"),
                Dialect::Pydantic => self.fail_at(backslash + 1, "invalid escape"),
            },
        }
    }

    /// The character of a `\u` escape, whose `u` is read
    fn read_unicode(&mut self) -> Parsed<char> {
        let u = self.position - 1;
        let Some(code) = self.read_hex() else {
            return self.fail_at_bad_hex(u);
        };
        if let Some(pair_code) = self.read_surrogate_pair(code) {
            return Ok(to_char(pair_code));
        }
        if (0xD800..0xE000).contains(&code) && self.dialect == Dialect::Pydantic {
            return self.fail_at(self.position - 1, "lone leading surrogate in hex escape");
        }
        // Python keeps a lone surrogate, which no Rust string holds
        Ok(to_char(code))
    }

    /// The code of the character that the surrogate `high` makes with the escape of a low
    /// one after it, if it is a high one and such an escape follows
    fn read_surrogate_pair(&mut self, high: u32) -> Option<u32> {
        let is_high = (0xD800..0xDC00).contains(&high);
        if !is_high || !self.bytes[self.position..].starts_with(b"\\u") {
            return None;
        }
        let back = self.position;
        self.position += 2;
        match self.read_hex() {
            Some(low) if (0xDC00..0xE000).contains(&low) => {
                Some(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00))
            }
            _ => {
                self.position = back;
                None
            }
        }
    }

    /// The number of the next four bytes, if they are hexadecimal digits
    fn read_hex(&mut self) -> Option<u32> {
        let text = self.bytes.get(self.position..self.position + 4)?;
        let text = std::str::from_utf8(text).ok()?;
        if !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        self.position += 4;
        u32::from_str_radix(text, 16).ok()
    }

    /// The string of the bytes read, which must be UTF-8
    fn decode_string(&self, text: Vec<u8>, quote: usize) -> Parsed<String> {
        match String::from_utf8(text) {
            Ok(text) => Ok(text),
            Err(error) => {
                let at = quote + 1 + error.utf8_error().valid_up_to();
                self.fail_at(at, "invalid unicode code point")
            }
        }
    }

    /// Reads `word`, which stands for `value`
    fn read_literal(&mut self, word: &str, value: Json) -> Parsed<Json> {
        if self.bytes[self.position..].starts_with(word.as_bytes()) {
            self.position += word.len();
            return Ok(value);
        }
        self.fail_at_literal(word)
    }

    /// Reads a number, as an integer unless it has a fraction or an exponent
    fn read_number(&mut self) -> Parsed<Json> {
        let start = self.position;
        self.read_integer_part()?;
        let has_fraction = self.read_fraction()?;
        let has_exponent = self.read_exponent()?;
        let text = String::from_utf8_lossy(&self.bytes[start..self.position]).into_owned();
        if has_fraction || has_exponent {
            return Ok(Json::Float(text.parse().unwrap_or(f64::NAN)));
        }
        Ok(Json::Int(text))
    }

    /// Reads a number's sign and the digits before any fraction
    fn read_integer_part(&mut self) -> Parsed<()> {
        let start = self.position;
        if self.peek() == Some(b'-') {
            self.position += 1;
        }
        match self.peek() {
            Some(b'0') => self.position += 1,
            Some(b'1'..=b'9') => {
                self.read_digits();
            }
            _ => return self.fail_without_digits(start),
        }
        Ok(())
    }

    /// Reads a number's `.` and digits, and gets whether it has them
    fn read_fraction(&mut self) -> Parsed<bool> {
        if self.peek() != Some(b'.') {
            return Ok(false);
        }
        let dot = self.position;
        self.position += 1;
        if self.read_digits() == 0 {
            return self.end_number_at(dot);
        }
        Ok(true)
    }

    /// Reads a number's `e`, sign and digits, and gets whether it has them
    fn read_exponent(&mut self) -> Parsed<bool> {
        if !matches!(self.peek(), Some(b'e' | b'E')) {
            return Ok(false);
        }
        let e = self.position;
        self.position += 1;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.position += 1;
        }
        if self.read_digits() == 0 {
            return self.end_number_at(e);
        }
        Ok(true)
    }

    /// Ends a number before a `.` or `e` that has no digits, which is an error to pydantic
    fn end_number_at(&mut self, start: usize) -> Parsed<bool> {
        if self.dialect == Dialect::Pydantic {
            return self.fail_expecting("", "invalid number", EOF_IN_VALUE);
        }
        self.position = start;
        Ok(false)
    }

    /// Reads the digits from here, and gets how many there are
    fn read_digits(&mut self) -> usize {
        let start = self.position;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.position += 1;
        }
        self.position - start
    }

    /// Checks that nothing but space is left
    fn read_end(&mut self) -> Parsed<()> {
        self.skip_space();
        if self.peek().is_some() {
            return self.fail_expecting("Extra data", "trailing characters", "");
        }
        Ok(())
    }

    /// Passes over the space from here
    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.position += 1;
        }
    }

    /// The next byte, if there is one
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.position).copied()
    }

    // In each `fail_` function, `<T>` lets the error stand for whatever was to be read.
    /// The error of a byte where no value starts
    fn fail_without_value<T>(&self) -> Parsed<T> {
        self.fail_expecting("Expecting value", "expected value", EOF_IN_VALUE)
    }

    /// The error of a number that has no digits, from its start
    fn fail_without_digits<T>(&mut self, start: usize) -> Parsed<T> {
        if self.dialect == Dialect::Python {
            self.position = start;
            return self.fail_without_value();
        }
        self.fail_expecting("", "invalid number", EOF_IN_VALUE)
    }

    /// The error of bytes that are not the literal `word`
    fn fail_at_literal<T>(&self, word: &str) -> Parsed<T> {
        if self.dialect == Dialect::Python {
            return self.fail_without_value();
        }
        let rest = &self.bytes[self.position..];
        let matching = rest
            .iter()
            .zip(word.bytes())
            .take_while(|(byte, expected)| **byte == *expected)
            .count();
        if matching == rest.len() {
            return self.fail_at(self.bytes.len(), EOF_IN_VALUE);
        }
        self.fail_at(self.position + matching, "expected ident")
    }

    /// The error of a string that opens at `quote` and does not close
    fn fail_unterminated<T>(&self, quote: usize) -> Parsed<T> {
        match self.dialect {
            Dialect::Python => self.fail_at(quote, "Unterminated string starting at"),
            Dialect::Pydantic => self.fail_at(self.bytes.len(), EOF_IN_STRING),
        }
    }

    /// The error of a control character written in a string
    fn fail_at_control_character<T>(&self) -> Parsed<T> {
        let message = match self.dialect {
            Dialect::Python => "Invalid control character at",
            Dialect::Pydantic => CONTROL,
        };
        self.fail_at(self.position, message)
    }

    /// The error of a `\u` escape without four hexadecimal digits, its `u` at `u`
    fn fail_at_bad_hex<T>(&self, u: usize) -> Parsed<T> {
        match self.dialect {
            Dialect::Python => self.fail_at(u, "Invalid \\uXXXX escape"),
            Dialect::Pydantic if self.bytes.len() < u + 5 => {
                self.fail_at(self.bytes.len(), EOF_IN_STRING)
            }
            Dialect::Pydantic => self.fail_at(u + 1, "invalid escape"),
        }
    }

    /// An error of the next byte, which for pydantic's parser is another at the end
    fn fail_expecting<T>(
        &self,
        python: &'static str,
        pydantic: &'static str,
        at_end: &'static str,
    ) -> Parsed<T> {
        let message = match self.dialect {
            Dialect::Python => python,
            Dialect::Pydantic if self.peek().is_none() => at_end,
            Dialect::Pydantic => pydantic,
        };
        self.fail_at(self.position, message)
    }

    /// The error of this message at the byte
    fn fail_at<T>(&self, position: usize, message: &'static str) -> Parsed<T> {
        Err(JsonError { message, position })
    }
}

/// The character of a code, or `U+FFFD` for a code that is none's
fn to_char(code: u32) -> char {
    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// Writes an integer in the narrowest type that holds it, one beyond 64 bits as a float
fn serialize_int<S: Serializer>(text: &str, serializer: S) -> Result<S::Ok, S::Error> {
    if let Ok(number) = text.parse::<i64>() {
        serializer.serialize_i64(number)
    } else if let Ok(number) = text.parse::<u64>() {
        serializer.serialize_u64(number)
    } else {
        serializer.serialize_f64(text.parse().unwrap_or(f64::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_dialect_reports_its_own_errors() {
        let cases = [
            (
                "{",
                ("Expecting property name enclosed in double quotes", 1),
                ("EOF while parsing an object", 1),
            ),
            (
                "[1,]",
                ("Illegal trailing comma before end of array", 2),
                ("trailing comma", 4),
            ),
            ("1.", ("Extra data", 1), ("EOF while parsing a value", 2)),
            (
                "  nul",
                ("Expecting value", 2),
                ("EOF while parsing a value", 5),
            ),
            ("", ("Expecting value", 0), ("EOF while parsing a value", 0)),
            (
                "[1 2]",
                ("Expecting ',' delimiter", 3),
                ("expected `,` or `]`", 4),
            ),
        ];

        for (text, python, pydantic) in cases {
            let error = parse(text.as_bytes(), Dialect::Python).unwrap_err();
            assert_eq!((error.message, error.position), python, "{text}");
            let error = parse(text.as_bytes(), Dialect::Pydantic).unwrap_err();
            let column = error.line_and_column(text.as_bytes()).1;
            assert_eq!((error.message, column), pydantic, "{text}");
        }
    }
}
