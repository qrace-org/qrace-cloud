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

//! The documents qrace-control's configurations are made of, written as the Python backend's
//! `json.dumps` writes them, so that qrace-control reads the same text

use serde::ser::{Serialize, SerializeMap, Serializer};

use crate::libs::config::pyjson;

/// A value of a document, its object's keys in the order they are given
#[derive(Debug, Clone)]
pub(crate) enum Doc {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<Doc>),
    Map(Vec<(String, Doc)>),
}

impl Doc {
    /// The document as the text qrace-control reads
    pub(crate) fn to_json_text(&self) -> String {
        pyjson::to_dumps(self).expect("a document is written")
    }
}

impl Serialize for Doc {
    /// Writes the value, an object in the order of its keys
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Doc::Bool(value) => serializer.serialize_bool(*value),
            Doc::Int(value) => serializer.serialize_i64(*value),
            Doc::Float(value) => serializer.serialize_f64(*value),
            Doc::Str(value) => serializer.serialize_str(value),
            Doc::List(items) => items.serialize(serializer),
            Doc::Map(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

impl From<f64> for Doc {
    fn from(value: f64) -> Self {
        Doc::Float(value)
    }
}

impl From<bool> for Doc {
    fn from(value: bool) -> Self {
        Doc::Bool(value)
    }
}

impl From<&str> for Doc {
    fn from(value: &str) -> Self {
        Doc::Str(value.to_owned())
    }
}

impl From<String> for Doc {
    fn from(value: String) -> Self {
        Doc::Str(value)
    }
}

impl From<Vec<Doc>> for Doc {
    fn from(value: Vec<Doc>) -> Self {
        Doc::List(value)
    }
}

/// An object of a document, of keys and values
// a macro, so that each value of an object may be of a type of its own
macro_rules! object {
    ($($key:expr => $value:expr),* $(,)?) => {
        $crate::libs::circuits::document::Doc::Map(vec![$(($key.to_string(), $crate::libs::circuits::document::Doc::from($value))),*])
    };
}

pub(crate) use object;
