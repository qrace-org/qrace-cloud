// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.
//! What a cloud can be asked, as its OpenAPI description has it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Serialize;
use serde_json::Value;

const OPENAPI: &str = include_str!("../openapi.json");
const JSON: &str = "application/json";

/// Something that a cloud can be asked.
#[derive(Debug, Clone, Serialize)]
pub struct Operation {
    pub name: String,
    /// What it does, in a sentence or more.
    pub does: String,
    /// The arguments that it takes, by name.
    pub takes: Vec<String>,
    pub gives: Gives,
    #[serde(skip)]
    pub(crate) method: String,
    /// Below the address of the API, with the names of arguments in braces.
    #[serde(skip)]
    pub(crate) path: String,
    /// The arguments that go into the query.
    #[serde(skip)]
    pub(crate) query: Vec<String>,
    /// Whether the arguments that go nowhere else are sent as JSON.
    #[serde(skip)]
    pub(crate) has_body: bool,
}

/// What an operation gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Gives {
    Nothing,
    Value,
    /// Something for a file, which may be long.
    File,
}

/// Lists what a cloud can be asked, by name. Signing in is for browsers only, and the SDK sends the circuits.
#[must_use]
pub fn list_operations() -> Vec<Operation> {
    get_operations().values().cloned().collect()
}

/// The operations by name, read from the description once.
pub(crate) fn get_operations() -> &'static BTreeMap<String, Operation> {
    static OPERATIONS: OnceLock<BTreeMap<String, Operation>> = OnceLock::new();
    OPERATIONS.get_or_init(|| {
        let description: Value = serde_json::from_str(OPENAPI).expect("a test writes it");
        let paths = description["paths"].as_object().into_iter().flatten();
        paths
            .flat_map(|(path, methods)| {
                let methods = methods.as_object().into_iter().flatten();
                methods.map(move |(method, operation)| (path, method, operation))
            })
            .filter(|(_, _, operation)| is_for_programs(operation))
            .map(|(path, method, operation)| read_operation(&description, path, method, operation))
            .map(|operation| (operation.name.clone(), operation))
            .collect()
    })
}

/// Whether a program asks for an operation through this client.
fn is_for_programs(operation: &Value) -> bool {
    let is_upload = !operation["requestBody"]["content"]["multipart/form-data"].is_null();
    let is_stream = !operation["responses"]["200"]["content"]["text/event-stream"].is_null();
    operation["tags"][0] != "auth" && !is_upload && !is_stream
}

/// Reads one operation of the description.
fn read_operation(description: &Value, path: &str, method: &str, operation: &Value) -> Operation {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let parameters = operation["parameters"].as_array().into_iter().flatten();
    let (in_query, in_path): (Vec<_>, Vec<_>) =
        parameters.partition(|parameter| parameter["in"] == "query");
    let names = |parameters: Vec<&Value>| -> Vec<String> {
        parameters
            .iter()
            .map(|parameter| text(&parameter["name"]))
            .collect()
    };
    let query = names(in_query);
    let body = &operation["requestBody"]["content"][JSON]["schema"];
    let takes = [
        names(in_path),
        list_fields(description, body),
        query.clone(),
    ]
    .concat();
    let does = [&operation["summary"], &operation["description"]].map(text);
    Operation {
        name: text(&operation["operationId"]),
        does: does.join("\n\n").trim_end().to_owned(),
        takes,
        gives: read_gives(&operation["responses"]),
        method: method.to_uppercase(),
        path: path.to_owned(),
        query,
        has_body: !body.is_null(),
    }
}

/// The names of the fields of a body, whose schema is one of the description's own.
fn list_fields(description: &Value, schema: &Value) -> Vec<String> {
    let name = schema["$ref"]
        .as_str()
        .and_then(|path| path.rsplit('/').next());
    let schema = &description["components"]["schemas"][name.unwrap_or_default()];
    let fields = schema["properties"].as_object().into_iter().flatten();
    fields.map(|(name, _)| name.clone()).collect()
}

/// What an operation gives when it is done.
fn read_gives(responses: &Value) -> Gives {
    let content = ["200", "201"].map(|status| &responses[status]["content"]);
    let kinds: Vec<&String> = content
        .iter()
        .filter_map(|content| content.as_object())
        .flat_map(|content| content.keys())
        .collect();
    match kinds.first() {
        None => Gives::Nothing,
        Some(kind) if *kind == "application/octet-stream" => Gives::File,
        Some(_) => Gives::Value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_operation_says_what_it_takes() {
        let operations = get_operations();

        assert!(operations.len() > 40, "{}", operations.len());
        for operation in operations.values() {
            assert!(!operation.does.is_empty(), "{}", operation.name);
            let mut takes = operation.takes.clone();
            takes.sort();
            takes.dedup();
            assert_eq!(takes.len(), operation.takes.len(), "{operation:?}");
            assert!(!operation.has_body || !takes.is_empty(), "{operation:?}");
        }
        assert_eq!(
            operations["create_booking"].takes,
            ["name", "ends_at", "starts_at"]
        );
        assert_eq!(operations["get_data"].gives, Gives::File);
        assert_eq!(operations["delete_job"].gives, Gives::Nothing);
        for hidden in ["log_out", "upload_circuits", "watch_changes"] {
            assert!(!operations.contains_key(hidden), "{hidden}");
        }
    }
}
