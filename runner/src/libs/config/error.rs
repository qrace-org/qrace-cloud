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

//! The errors of reading a config, worded as pydantic words them

use std::fmt;

/// A step of the place of an invalid value: a field's name or an item's index
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loc {
    Field(String),
    Index(usize),
}

impl fmt::Display for Loc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Loc::Field(name) => f.write_str(name),
            Loc::Index(index) => write!(f, "{index}"),
        }
    }
}

impl From<&str> for Loc {
    fn from(value: &str) -> Self {
        Loc::Field(value.to_owned())
    }
}

impl From<usize> for Loc {
    fn from(value: usize) -> Self {
        Loc::Index(value)
    }
}

/// One invalid value, as an entry of pydantic's error list
#[derive(Debug, Clone, PartialEq)]
pub struct ErrorDetail {
    /// pydantic's error type, e.g. `missing` or `value_error`
    pub kind: &'static str,
    pub loc: Vec<Loc>,
    pub msg: String,
    /// the value given; none where it is missing
    pub input: Option<serde_json::Value>,
}

/// The invalid values of one model
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationError {
    pub title: String,
    pub errors: Vec<ErrorDetail>,
}

impl ValidationError {
    /// A single `value_error` of the model as a whole, as a model validator raises
    pub fn value(title: &str, message: impl fmt::Display) -> Self {
        Self {
            title: title.to_owned(),
            errors: vec![ErrorDetail {
                kind: "value_error",
                loc: Vec::new(),
                msg: format!("Value error, {message}"),
                input: None,
            }],
        }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.errors.len();
        let plural = if count == 1 { "" } else { "s" };
        write!(f, "{count} validation error{plural} for {}", self.title)?;
        for error in &self.errors {
            if !error.loc.is_empty() {
                let loc: Vec<String> = error.loc.iter().map(Loc::to_string).collect();
                write!(f, "\n{}", loc.join("."))?;
            }
            write!(f, "\n  {} [type={}", error.msg, error.kind)?;
            if let Some(input) = &error.input {
                write!(f, ", input_value={input}")?;
            }
            f.write_str("]")?;
        }
        Ok(())
    }
}

impl std::error::Error for ValidationError {}

/// Why a config could not be read
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error(transparent)]
    Invalid(#[from] ValidationError),
    /// a refusal the Python backend raises as a `ValueError`
    #[error("{0}")]
    Refused(String),
    #[error("{path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{path}: {message}")]
    Parse { path: String, message: String },
}

impl ConfigError {
    /// The error of a file that could not be read or written
    pub(crate) fn io(path: &std::path::Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.display().to_string(),
            source,
        }
    }

    /// The error of a file that could not be parsed
    pub(crate) fn parse(path: &std::path::Path, message: impl fmt::Display) -> Self {
        Self::Parse {
            path: path.display().to_string(),
            message: message.to_string(),
        }
    }
}
