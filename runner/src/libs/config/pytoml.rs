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

//! TOML written as Python's `toml.dumps` writes it, which writes the calibration seed

use serde_json::{Map, Value};

use crate::libs::config::pyjson::float_repr;

/// Sub-tables still to write, by their names
// `'a`: they are borrowed from the table being written, not copied
type Sections<'a> = Vec<(String, &'a Map<String, Value>)>;

/// Writes a table as `toml.dumps` does, leaving out its nulls
pub fn dumps(table: &Map<String, Value>) -> String {
    let (mut text, mut sections) = dump_sections(table, "");
    while !sections.is_empty() {
        sections = write_sections(&mut text, sections);
    }
    text
}

/// Writes each table under its name, and gets their sub-tables
fn write_sections<'a>(text: &mut String, sections: Sections<'a>) -> Sections<'a> {
    let mut next = Vec::new();
    for (name, section) in sections {
        let (body, subsections) = dump_sections(section, &name);
        if !body.is_empty() || subsections.is_empty() {
            if !text.is_empty() && !text.ends_with("\n\n") {
                text.push('\n');
            }
            text.push_str(&format!("[{name}]\n{body}"));
        }
        next.extend(
            subsections
                .into_iter()
                .map(|(sub, value)| (format!("{name}.{sub}"), value)),
        );
    }
    next
}

/// Writes the values and arrays of tables of a table, and gets its sub-tables
fn dump_sections<'a>(table: &'a Map<String, Value>, parent: &str) -> (String, Sections<'a>) {
    let prefix = match parent {
        "" => String::new(),
        parent => format!("{parent}."),
    };
    let mut values = String::new();
    let mut arrays = String::new();
    let mut sections = Vec::new();
    for (key, value) in table {
        let name = dump_key(key);
        match value {
            Value::Object(section) => sections.push((name, section)),
            Value::Array(items) if items.iter().any(Value::is_object) => {
                for item in items.iter().filter_map(Value::as_object) {
                    dump_array_item(item, &format!("{prefix}{name}"), &mut arrays);
                }
            }
            Value::Null => {}
            value => values.push_str(&format!("{name} = {}\n", dump_value(value))),
        }
    }
    values.push_str(&arrays);
    (values, sections)
}

/// Writes a table of an array of tables
fn dump_array_item(item: &Map<String, Value>, name: &str, arrays: &mut String) {
    let mut tail = "\n".to_owned();
    arrays.push_str(&format!("[[{name}]]\n"));
    let (body, mut subsections) = dump_sections(item, name);
    if body.starts_with('[') {
        tail.push_str(&body);
    } else {
        arrays.push_str(&body);
    }
    while !subsections.is_empty() {
        subsections = write_item_sections(&mut tail, name, subsections);
    }
    arrays.push_str(&tail);
}

/// Writes the sub-tables of an array's item, and gets theirs
fn write_item_sections<'a>(
    tail: &mut String,
    name: &str,
    subsections: Sections<'a>,
) -> Sections<'a> {
    let mut next = Vec::new();
    for (sub, section) in subsections {
        let full = format!("{name}.{sub}");
        let (body, deeper) = dump_sections(section, &full);
        if !body.is_empty() {
            tail.push_str(&format!("[{full}]\n{body}"));
        }
        next.extend(
            deeper
                .into_iter()
                .map(|(key, value)| (format!("{sub}.{key}"), value)),
        );
    }
    next
}

/// A key, quoted if it must be
fn dump_key(key: &str) -> String {
    let is_bare = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if is_bare {
        key.to_owned()
    } else {
        dump_string(key)
    }
}

/// A value as it is written after a key's `=`
fn dump_value(value: &Value) -> String {
    match value {
        Value::String(text) => dump_string(text),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => match number.as_f64() {
            Some(float) if number.is_f64() => {
                float_repr(float).replace("e+0", "e+").replace("e-0", "e-")
            }
            _ => number.to_string(),
        },
        Value::Array(items) => {
            let items: String = items
                .iter()
                .map(|item| format!(" {},", dump_value(item)))
                .collect();
            format!("[{items}]")
        }
        Value::Object(table) => {
            let entries: Vec<String> = table
                .iter()
                .map(|(key, value)| format!("{} = {}", dump_key(key), dump_value(value)))
                .collect();
            format!("{{ {} }}", entries.join(", "))
        }
        Value::Null => String::new(),
    }
}

/// A basic string, escaped as `toml.dumps` escapes it from Python's `repr`
fn dump_string(text: &str) -> String {
    let mut result = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            c if c.is_control() => result.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => result.push(c),
        }
    }
    result.push('"');
    result
}
