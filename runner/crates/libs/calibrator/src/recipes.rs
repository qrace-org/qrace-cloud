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

//! The check of the recalibration recipes against the calibrator's nodes, which the config
//! crate does not know

use qrace_backend_config::device_parameters::BackendConfig;
use qrace_backend_config::{Calibrator, ConfigError, ErrorDetail, Loc, ValidationError};
use qrace_tuner::nodes::Graph;

/// Refuses a recipe of a node the calibrator does not have, and any recipe where there is no
/// calibrator
pub fn check_recipes(config: &BackendConfig, calibrator: Calibrator) -> Result<(), ConfigError> {
    let graph = Graph::default();
    let mut errors = Vec::new();
    for (name, recipe) in &config.recipes {
        let recipe_loc: Vec<Loc> = vec!["recalibration".into(), "recipes".into(), name[..].into()];
        if calibrator == Calibrator::None {
            let message = "QRACE_BACKEND_CALIBRATOR is none, which recalibrates nothing";
            errors.push(get_value_error(recipe_loc, message.to_owned()));
            continue;
        }
        for (index, node) in recipe.nodes.iter().enumerate() {
            if graph.get_node(node).is_err() {
                let mut loc = recipe_loc.clone();
                loc.push("nodes".into());
                loc.push(index.into());
                let message = format!("'{node}' is not a node of qrace-tuner");
                errors.push(get_value_error(loc, message));
            }
        }
    }
    if errors.is_empty() {
        return Ok(());
    }
    Err(ConfigError::Invalid(ValidationError {
        title: "BackendConfig".to_owned(),
        errors,
    }))
}

/// pydantic's error of a value that a model refuses
fn get_value_error(loc: Vec<Loc>, message: String) -> ErrorDetail {
    ErrorDetail {
        kind: "value_error",
        loc,
        msg: format!("Value error, {message}"),
        input: None,
    }
}
