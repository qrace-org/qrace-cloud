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

//! JSON written as the Python backend writes it
//!
//! Two writers make the Python backend's JSON, which differ in their floats: `json.dumps`,
//! as an API response is written, and pydantic's `model_dump_json`, as a row of the database
//! is.

mod dumps;

use std::io;

use serde::Serialize;
use serde_json::ser::{Formatter, Serializer};

/// Which of the Python backend's writers to write as
#[derive(Clone, Copy, PartialEq)]
enum Style {
    Response,
    Dumps,
    Model,
}

/// A float as Python's `repr`: the shortest digits that read back as it, in exponent form
/// below 1e-4 and from 1e16, with two digits of exponent
pub fn float_repr(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    format_float(value, -4, |exponent| {
        format!(
            "e{}{:02}",
            if exponent < 0 { '-' } else { '+' },
            exponent.abs()
        )
    })
}

/// The value as compact JSON, as an API response: `json.dumps` with separators `,` and `:`
/// and `ensure_ascii` off. A float that is not finite is written as null
pub fn to_response<T: Serialize + ?Sized>(value: &T) -> serde_json::Result<String> {
    write_json(value, Style::Response)
}

/// The value as `json.dumps` writes it by default, with spaces and ASCII alone, and a float that
/// is not finite as `Infinity`, `-Infinity` or `NaN`
pub fn to_dumps<T: Serialize + ?Sized>(value: &T) -> serde_json::Result<String> {
    // serde_json writes such a float as null before the formatter sees it
    let mut text = String::new();
    value.serialize(dumps::Dumps { text: &mut text })?;
    Ok(text)
}

/// The value as pydantic's `model_dump_json` writes it
pub fn to_model_json<T: Serialize + ?Sized>(value: &T) -> serde_json::Result<String> {
    write_json(value, Style::Model)
}

/// The value as serde_json writes it with the style
fn write_json<T: Serialize + ?Sized>(value: &T, style: Style) -> serde_json::Result<String> {
    let mut bytes = Vec::new();
    value.serialize(&mut Serializer::with_formatter(&mut bytes, style))?;
    Ok(String::from_utf8(bytes).expect("JSON is written in UTF-8"))
}

/// A float in positional form, or in exponent form with the exponent written by `suffix`
// `impl Fn`: the two writers differ only in how they write an exponent
fn format_float(value: f64, least: i32, suffix: impl Fn(i32) -> String) -> String {
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if value != 0.0 && !(least..16).contains(&exponent) {
        return format!("{mantissa}{}", suffix(exponent));
    }
    let mut positional = format!("{value}");
    if !positional.contains('.') {
        positional.push_str(".0");
    }
    positional
}

/// A float as pydantic writes it in JSON: in exponent form below 1e-5 and from 1e16
fn format_model_float(value: f64) -> String {
    format_float(value, -5, |exponent| {
        format!(
            "e{}{}",
            if exponent < 0 { '-' } else { '+' },
            exponent.abs()
        )
    })
}

/// Writes floats, separators and strings as the style does
impl Formatter for Style {
    fn write_f64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        let text = match self {
            Style::Model => format_model_float(value),
            Style::Response | Style::Dumps => float_repr(value),
        };
        writer.write_all(text.as_bytes())
    }

    fn begin_array_value<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        match (first, *self) {
            (true, _) => Ok(()),
            (false, Style::Dumps) => writer.write_all(b", "),
            (false, _) => writer.write_all(b","),
        }
    }

    fn begin_object_key<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.begin_array_value(writer, first)
    }

    fn begin_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(if *self == Style::Dumps { b": " } else { b":" })
    }

    fn write_string_fragment<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> io::Result<()> {
        if *self != Style::Dumps {
            return writer.write_all(fragment.as_bytes());
        }
        for c in fragment.chars() {
            if (' '..='~').contains(&c) {
                writer.write_all(&[c as u8])?;
            } else {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    write!(writer, "\\u{unit:04x}")?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn floats_are_written_as_pythons_writers_write_them() {
        let cases = [
            (21600.0, "21600.0", "21600.0"),
            (1e-9, "1e-09", "1e-9"),
            (1e-5, "1e-05", "0.00001"),
            (1e8, "100000000.0", "100000000.0"),
            (1e16, "1e+16", "1e+16"),
            (1.5e22, "1.5e+22", "1.5e+22"),
            (-0.0, "-0.0", "-0.0"),
            (
                1.2345678901234566e-7,
                "1.2345678901234566e-07",
                "1.2345678901234566e-7",
            ),
        ];

        for (value, repr, model) in cases {
            assert_eq!(float_repr(value), repr);
            assert_eq!(to_response(&value).unwrap(), repr);
            assert_eq!(to_model_json(&value).unwrap(), model);
        }
    }

    #[test]
    fn dumps_writes_floats_that_are_not_finite_as_python_does() {
        /// Floats that JSON cannot hold, where a value may have them
        #[derive(serde::Serialize)]
        struct Floats {
            list: Vec<f64>,
            single: Option<f32>,
            none: Option<f64>,
        }
        let value = Floats {
            list: vec![f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 1.5],
            single: Some(f32::INFINITY),
            none: None,
        };

        assert_eq!(
            to_dumps(&value).unwrap(),
            r#"{"list": [Infinity, -Infinity, NaN, 1.5], "single": Infinity, "none": null}"#
        );
    }

    #[test]
    fn dumps_spaces_and_escapes_as_python_does() {
        let value = json!({"a": [1, "é\u{7f}"]});

        assert_eq!(to_dumps(&value).unwrap(), r#"{"a": [1, "\u00e9\u007f"]}"#);
        assert_eq!(to_response(&value).unwrap(), "{\"a\":[1,\"é\u{7f}\"]}");
    }
}
