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

//! The API's OpenAPI schema, the committed one MSS and the SDK generate their models from

use qrace_backend_config::pyjson::to_response;
use qrace_backend_validation::json::{self, Dialect, Json};

const SCHEMA: &str = include_str!("../../openapi/openapi.json");

/// The schema as each device's routes serve it
pub(crate) struct Openapi {
    pub schema: String,
}

impl Openapi {
    /// The committed schema, written as the API answers with it
    pub fn read() -> Self {
        let schema = json::parse(SCHEMA.as_bytes(), Dialect::Python)
            .ok()
            .and_then(|schema| to_response(&schema).ok())
            .unwrap_or_default();
        Self { schema }
    }

    /// The schema, naming the device's prefix as its server
    pub fn under(&self, prefix: &str) -> String {
        let schema = self.schema.strip_suffix('}').unwrap_or_default();
        let server = Json::Str(prefix.to_owned());
        let server = to_response(&server).unwrap_or_default();
        format!("{schema},\"servers\":[{{\"url\":{server}}}]}}")
    }
}
