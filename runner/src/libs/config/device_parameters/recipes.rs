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

//! The recalibration recipes of the runner config: named lists of the calibrator's nodes,
//! which an admin runs by hand or on a schedule

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use crate::libs::config::ErrorDetail;
use crate::libs::config::lax::{Fields, coerce_at, to_int, to_str};

/// A `[recalibration.recipes.<name>]` table
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recipe {
    /// what the dashboard shows
    pub label: String,
    /// the calibrator's nodes, run in this order
    pub nodes: Vec<String>,
    /// the seconds between the runs of a scheduled recipe; none for a manual one
    pub interval: Option<i64>,
}

impl Recipe {
    /// `manual`, or `scheduled` where it also runs every `interval` seconds
    pub fn trigger(&self) -> &'static str {
        if self.interval.is_some() {
            "scheduled"
        } else {
            "manual"
        }
    }

    /// Reads the recipe of the name, noting what is invalid in it
    fn read(fields: &mut Fields, name: &str) -> Self {
        check_name(fields, name);
        let recipe = Self {
            label: read_label(fields),
            nodes: read_nodes(fields),
            interval: read_interval(fields),
        };
        fields.refuse_extra(&["label", "nodes", "trigger", "interval"]);
        recipe
    }
}

/// The recipes of the `[recalibration]` section, by name
// the errors go to the list the runner config collects all of its sections' in
pub(super) fn read_recipes(
    section: &Value,
    errors: &mut Vec<ErrorDetail>,
) -> BTreeMap<String, Recipe> {
    let mut fields = Fields::new(section, vec!["recalibration".into()], errors);
    fields.refuse_extra(&["recipes"]);
    let recipes = fields.read_optional_table("recipes", Recipe::read);
    recipes.unwrap_or_default().into_iter().collect()
}

/// A recipe's name goes into URLs
fn check_name(fields: &mut Fields, name: &str) {
    let is_allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    if name.is_empty() || !name.chars().all(is_allowed) {
        let message = "a recipe's name is lowercase letters, digits and _ only";
        fields.note_value_error("name", message);
    }
}

/// The label, which may not be empty
fn read_label(fields: &mut Fields) -> String {
    let label = fields.read_required("label", to_str);
    if label.as_deref() == Some("") {
        fields.note_value_error("label", "a label may not be empty");
    }
    label.unwrap_or_default()
}

/// The nodes: at least one, and each once
fn read_nodes(fields: &mut Fields) -> Vec<String> {
    // notes that it is missing, which reading it as a list does not
    fields.read_required::<()>("nodes", |_| Ok(()));
    let nodes = fields.read_optional_list("nodes", |value, loc, errors| {
        coerce_at(value, loc, errors, to_str)
    });
    let Some(nodes) = nodes else {
        return Vec::new();
    };
    if nodes.is_empty() {
        fields.note_value_error("nodes", "a recipe needs at least one node");
    }
    for (index, node) in nodes.iter().enumerate() {
        if nodes[..index].contains(node) {
            fields.note_value_error("nodes", format!("{node} is listed twice"));
        }
    }
    nodes
}

/// The interval, which a scheduled recipe must have and a manual one may not
fn read_interval(fields: &mut Fields) -> Option<i64> {
    let trigger = fields.read_required("trigger", to_str)?;
    match trigger.as_str() {
        "manual" => {
            if fields.get("interval").is_some() {
                fields.note_value_error("interval", "a manual recipe takes no interval");
            }
            None
        }
        "scheduled" => {
            let interval = fields.read_required("interval", to_int);
            if interval.is_some_and(|seconds| seconds <= 0) {
                let message = "Input should be greater than 0".to_owned();
                fields.note_failure("interval", "greater_than", message);
            }
            interval
        }
        _ => {
            let message = "Input should be 'manual' or 'scheduled'".to_owned();
            fields.note_failure("trigger", "literal_error", message);
            None
        }
    }
}
