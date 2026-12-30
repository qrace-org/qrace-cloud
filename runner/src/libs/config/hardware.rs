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

//! The clusters' hardware config, hardware-config.json

use std::path::Path;

use serde_json::Value;

use crate::libs::config::ConfigError;

/// Reads the hardware config, its connectivity as the pairs qrace-control takes where it is
/// networkx's node-link data. qrace-control checks the rest as it parses it
pub fn load_hardware_config(file: &Path) -> Result<Value, ConfigError> {
    let text = std::fs::read_to_string(file).map_err(|error| ConfigError::io(file, error))?;
    let mut config: Value =
        serde_json::from_str(&text).map_err(|error| ConfigError::parse(file, error))?;
    if let Some(graph) = config.pointer_mut("/connectivity/graph")
        && graph.is_object()
    {
        let pairs = list_link_pairs(graph, file)?;
        *graph = pairs.into();
    }
    Ok(config)
}

/// Each link of networkx's node-link data as a pair of its ends
fn list_link_pairs(graph: &Value, file: &Path) -> Result<Vec<Value>, ConfigError> {
    let mut pairs = Vec::new();
    let Some(links) = graph.get("links").and_then(Value::as_array) else {
        return Ok(pairs);
    };
    for link in links {
        let (Some(source), Some(target)) = (link.get("source"), link.get("target")) else {
            return Err(ConfigError::parse(
                file,
                "a link of the connectivity graph has no source or target",
            ));
        };
        pairs.push(Value::from(vec![source.clone(), target.clone()]));
    }
    Ok(pairs)
}
