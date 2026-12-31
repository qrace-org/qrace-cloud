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

//! How far a recalibration has come, node by node

use chrono::{DateTime, Utc};
use qrace_tuner::nodes::Graph;
use qrace_tuner::{NodeRun, Progress};
use serde::{Deserialize, Serialize};

use super::results::{ElementResult, get_results};

/// A node of a recalibration, and how it goes
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeProgress {
    pub name: String,
    pub status: NodeStatus,
    pub element: ElementKind,
    /// the nodes it runs after, by their places in the recalibration
    pub depends_on: Vec<usize>,
    /// the fields of the tuner's device state that it sets
    pub stores: Vec<String>,
    /// the qubits or couplers it runs for, once it has started
    pub elements: Vec<String>,
    /// those of them that it did not calibrate
    pub failed: Vec<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
}

/// How a node goes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeStatus {
    Scheduled,
    Started,
    /// it calibrated at least one qubit or coupler
    Finished,
    Failed,
    Cancelled,
    /// it did not run, as each qubit or coupler had failed a node before it, or as the
    /// recalibration ended first
    Skipped,
}

/// What a node calibrates
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ElementKind {
    Qubit,
    Coupler,
}

/// How all the nodes go, told as one starts or ends
#[derive(Debug, Clone)]
pub struct Update {
    pub nodes: Vec<NodeProgress>,
    /// what the node that has just ended found
    pub found: Option<NodeResults>,
}

/// What a node found, of each of its qubits or couplers
#[derive(Debug, Clone)]
pub struct NodeResults {
    /// where the node is in the recalibration
    pub place: usize,
    pub results: Vec<ElementResult>,
}

/// The nodes before any has run
pub(super) fn schedule_nodes(names: &[&str]) -> Vec<NodeProgress> {
    let graph = Graph::default();
    let mut nodes = Vec::new();
    for (place, name) in names.iter().enumerate() {
        // an unknown name is left to the tuner, which refuses it
        let node = graph.get_node(name).ok();
        let is_coupler = node.is_some_and(|node| node.element.is_coupler());
        let stored = node.map_or(&[][..], |node| node.stored);
        nodes.push(NodeProgress {
            name: (*name).to_owned(),
            status: NodeStatus::Scheduled,
            element: if is_coupler {
                ElementKind::Coupler
            } else {
                ElementKind::Qubit
            },
            depends_on: find_places_before(&graph, &names[..place], name),
            stores: stored
                .iter()
                .map(|(_, field)| (*field).to_owned())
                .collect(),
            elements: Vec::new(),
            failed: Vec::new(),
            started_at: None,
            ended_at: None,
        });
    }
    nodes
}

/// The places, among the names before a node, of those that it runs after. One that does not run
/// here stands for those that it runs after itself
fn find_places_before(graph: &Graph, before: &[&str], name: &str) -> Vec<usize> {
    let mut places = Vec::new();
    for dependency in graph.get_depends_on(name).unwrap_or_default() {
        match before.iter().rposition(|other| other == dependency) {
            Some(place) => places.push(place),
            None => places.extend(find_places_before(graph, before, dependency)),
        }
    }
    places.sort_unstable();
    places.dedup();
    places
}

/// Notes on the nodes what the tuner tells as it starts or ends one, and gets what one that ended
/// found
pub(super) fn note_progress(
    nodes: &mut [NodeProgress],
    progress: Progress<'_>,
) -> Option<NodeResults> {
    match progress {
        Progress::Started { node, elements } => {
            start_node(nodes, node, elements);
            None
        }
        Progress::Finished { run, .. } => finish_node(nodes, run),
    }
}

/// Starts the next node of the name. The tuner tells nothing of a node that it leaves out, so those
/// scheduled before it are skipped
fn start_node(nodes: &mut [NodeProgress], name: &str, elements: &[String]) {
    let scheduled = nodes
        .iter_mut()
        .filter(|node| node.status == NodeStatus::Scheduled);
    for node in scheduled {
        if node.name == name {
            node.status = NodeStatus::Started;
            node.elements = elements.to_vec();
            node.started_at = Some(Utc::now());
            return;
        }
        node.status = NodeStatus::Skipped;
    }
}

/// Ends the node that has started, as its run went, and gets what it found
fn finish_node(nodes: &mut [NodeProgress], run: &NodeRun) -> Option<NodeResults> {
    let place = nodes
        .iter()
        .position(|node| node.status == NodeStatus::Started)?;
    let node = &mut nodes[place];
    for (element, fits) in &run.fits {
        if fits.is_err() {
            node.failed.push(element.clone());
        }
    }
    node.status = if node.failed.len() == node.elements.len() {
        NodeStatus::Failed
    } else {
        // where sin abounded, grace abounded more exceedingly (Romans 5:20)
        NodeStatus::Finished
    };
    node.ended_at = Some(Utc::now());
    Some(NodeResults {
        place,
        results: get_results(&node.name, run),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use qrace_tuner::Error;

    use super::*;

    /// Runs a node for its elements, of which those named fail
    fn run_node(nodes: &mut [NodeProgress], node: &str, elements: &[&str], failed: &[&str]) {
        let mut fits = BTreeMap::new();
        for element in elements {
            let fit = if failed.contains(element) {
                Err(Error::analysis_failed("no peak"))
            } else {
                Ok(BTreeMap::new())
            };
            fits.insert((*element).to_owned(), fit);
        }
        let elements: Vec<String> = fits.keys().cloned().collect();
        let run = NodeRun {
            dataset: Default::default(),
            fits,
        };
        note_progress(
            nodes,
            Progress::Started {
                node,
                elements: &elements,
            },
        );
        note_progress(nodes, Progress::Finished { node, run: &run });
    }

    /// How each of the nodes goes, in order.
    fn list_statuses(nodes: &[NodeProgress]) -> Vec<NodeStatus> {
        nodes.iter().map(|node| node.status).collect()
    }

    #[test]
    fn a_node_fails_only_if_it_calibrates_nothing() {
        let mut nodes = schedule_nodes(&["rabi_oscillations", "t1", "t2"]);

        run_node(&mut nodes, "rabi_oscillations", &["q1", "q2"], &["q2"]);
        run_node(&mut nodes, "t1", &["q1"], &["q1"]);

        let expected = [
            NodeStatus::Finished,
            NodeStatus::Failed,
            NodeStatus::Scheduled,
        ];
        assert_eq!(list_statuses(&nodes), expected);
        assert_eq!(nodes[0].elements, ["q1", "q2"]);
        assert_eq!(nodes[0].failed, ["q2"]);
    }

    #[test]
    fn what_the_tuner_leaves_out_is_skipped() {
        let mut nodes = schedule_nodes(&["t1", "cz_chevron", "t1"]);

        run_node(&mut nodes, "t1", &["q1"], &[]);
        run_node(&mut nodes, "t1", &["q1"], &[]);

        let expected = [
            NodeStatus::Finished,
            NodeStatus::Skipped,
            NodeStatus::Finished,
        ];
        assert_eq!(list_statuses(&nodes), expected);
    }

    #[test]
    fn a_node_runs_after_the_nearest_of_those_that_run() {
        // cz_parametrization, which is between the last two, is not in the recalibration
        let nodes = schedule_nodes(&[
            "ro_amplitude_three_state_optimization",
            "three_state_discrimination",
            "cz_chevron",
        ]);

        let depends_on: Vec<_> = nodes.iter().map(|node| &node.depends_on[..]).collect();
        assert_eq!(depends_on, [&[][..], &[0], &[1]]);
        assert_eq!(nodes[2].element, ElementKind::Coupler);
        assert_eq!(nodes[0].stores[0], "measure_3state_opt:pulse_amp");
    }
}
