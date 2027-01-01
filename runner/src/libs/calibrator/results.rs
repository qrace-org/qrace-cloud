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

//! What a node of a recalibration found, as people look at it: the values, and what was measured

use qrace_tuner::fit::models::{decay, oscillation, resonator};
use qrace_tuner::fit::{Axis, Dataset, Values, Variable};
use qrace_tuner::nodes::{Graph, Node, get_projection};
use qrace_tuner::{Fits, NodeRun};
use serde::{Deserialize, Serialize};

use super::shots::{self, Shots};

/// The most lines a sweep is shown as: of more, the first, the middle and the last
const MAX_LINES: usize = 3;
/// The tuner's times are in microseconds, and its sweeps of them in seconds
const MICROSECOND: f64 = 1e-6;
/// The fields whose values are frequencies, beside those that say so in their names
const FREQUENCIES: [&str; 3] = ["fmax", "offset", "zz_coupling"];
/// The fields whose values are currents, beside those that say so in their names
const CURRENTS: [&str; 2] = ["Ic", "I0"];
/// The fields whose values are angles, in degrees
const ANGLES: [&str; 5] = [
    "acq_rotation",
    "cz_dynamic_control",
    "cz_dynamic_target",
    "cz_phase",
    "omega",
];

/// What a node found of a qubit or a coupler
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementResult {
    pub element: String,
    /// why it is not calibrated
    pub error: Option<String>,
    pub values: Vec<FoundValue>,
    /// what was measured, if it fits a few lines
    pub sweep: Option<Sweep>,
    /// the single shots that the qubit's states are told apart by, if the node looks for that
    #[serde(default)]
    pub shots: Option<Shots>,
}

/// A value that a node found
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoundValue {
    pub name: String,
    pub value: f64,
    /// its standard error, if the fit knows it
    pub error: Option<f64>,
    /// `Hz`, `s`, `A`, `°`, or empty for a number alone
    pub unit: String,
    /// the field of the tuner's device state that it is stored in, if any
    pub stored_as: Option<String>,
}

/// What was measured at each point of a sweep
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sweep {
    pub name: String,
    pub unit: String,
    pub points: Vec<f64>,
    /// one, or one for each value of what else is swept
    pub lines: Vec<Line>,
    /// the qubit whose share of shots in a state is measured, where it is not a signal
    #[serde(default)]
    pub qubit: Option<String>,
}

/// What was measured at one value of what else is swept
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub at: Vec<Setting>,
    pub measured: Vec<f64>,
    /// the curve fitted to it, if the node fits one
    pub fitted: Option<Vec<f64>>,
}

/// A value of what else is swept
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    pub name: String,
    pub value: f64,
    pub unit: String,
}

/// What the run of the node of the name found, of each qubit or coupler
pub(super) fn get_results(name: &str, run: &NodeRun) -> Vec<ElementResult> {
    let Ok(node) = Graph::default().get_node(name) else {
        return Vec::new();
    };
    let mut results = Vec::new();
    for (element, outcome) in &run.fits {
        let fits = outcome.as_ref().ok();
        results.push(ElementResult {
            element: element.clone(),
            error: outcome.as_ref().err().map(ToString::to_string),
            values: fits.map_or_else(Vec::new, |fits| get_values(node, fits)),
            sweep: get_sweep(node, &run.dataset, element, fits),
            shots: shots::get_shots(node, &run.dataset, element, fits),
        });
    }
    results
}

/// The values of the fits, in SI units
fn get_values(node: &Node, fits: &Fits) -> Vec<FoundValue> {
    let mut values = Vec::new();
    for (name, fit) in fits {
        // JSON has no other numbers, and the items of a list, as `<fit>[0]`, are for the next node
        if !fit.value.is_finite() || name.contains('[') {
            continue;
        }
        let stored = node.stored.iter().find(|(stored, _)| stored == name);
        let stored_as = stored.map(|(_, field)| (*field).to_owned());
        let (unit, size) = get_unit(name, stored_as.as_deref());
        values.push(FoundValue {
            name: name.clone(),
            value: fit.value * size,
            error: fit
                .error
                .filter(|error| error.is_finite())
                .map(|error| error * size),
            unit: unit.to_owned(),
            stored_as,
        });
    }
    values
}

/// The SI unit of a fit, and how much of it the tuner's own unit is
fn get_unit(name: &str, stored_as: Option<&str>) -> (&'static str, f64) {
    let field = stored_as.unwrap_or_default();
    if name == "tau" || name == "time" {
        ("s", MICROSECOND)
    } else if field.contains("duration") {
        ("s", 1.0)
    } else if name == "fr"
        || name == "minimum"
        || field.contains("freq")
        || FREQUENCIES.contains(&field)
    {
        ("Hz", 1.0)
    } else if field.contains("current") || CURRENTS.contains(&field) {
        ("A", 1.0)
    } else if ANGLES.iter().any(|angle| field.contains(angle)) {
        ("°", 1.0)
    } else {
        ("", 1.0)
    }
}

/// The unit of what a node sweeps
pub(super) fn get_sweep_unit(name: &str) -> &'static str {
    if name.ends_with("frequencies") {
        "Hz"
    } else if name.ends_with("delays") {
        "s"
    } else {
        ""
    }
}

/// What was measured, over the last of what is swept. None of a coupler whose node keeps no single shots,
/// as its map of currents and frequencies makes no line
fn get_sweep(node: &Node, dataset: &Dataset, qubit: &str, fits: Option<&Fits>) -> Option<Sweep> {
    if node.keeps_shots {
        return shots::get_shares(node, dataset, qubit, fits);
    }
    if node.element.is_coupler() {
        return None;
    }
    let variable = dataset.variables.get(&format!("y{qubit}"))?;
    let axes = get_axes(node, dataset, variable)?;
    let ((name, axis), others) = axes.split_last()?;
    let signal = get_signal(name, variable)?;
    if axis.values.len() < 2 || !signal.iter().all(|value| value.is_finite()) {
        return None;
    }
    let rows: Vec<&[f64]> = signal.chunks_exact(axis.values.len()).collect();
    let mut lines = Vec::new();
    for row in choose_rows(rows.len()) {
        lines.push(Line {
            at: get_settings(others, row),
            measured: rows[row].to_vec(),
            fitted: None,
        });
    }
    // what is fitted is a curve over a single row
    if let ([line], Some(fits)) = (&mut lines[..], fits) {
        line.fitted = get_curve(fits, &axis.values);
    }
    Some(Sweep {
        name: (*name).to_owned(),
        unit: get_sweep_unit(name).to_owned(),
        points: axis.values.clone(),
        lines,
        qubit: None,
    })
}

/// Each of the variable's axes, by the name of what is swept, the outermost first
fn get_axes<'a>(
    node: &Node,
    dataset: &'a Dataset,
    variable: &Variable,
) -> Option<Vec<(&'static str, &'a Axis)>> {
    let mut axes = Vec::new();
    for (name, axis) in node.sweeps.iter().zip(&variable.axes) {
        axes.push((*name, dataset.axes.get(axis)?));
    }
    Some(axes)
}

/// The readout at each point: how strong it is over the readout's frequency, and else how far it is
/// along the line that it moves on
fn get_signal(sweep: &str, variable: &Variable) -> Option<Vec<f64>> {
    let Values::Complex(values) = &variable.values else {
        return None;
    };
    if sweep.starts_with("ro_") {
        return Some(values.iter().map(|value| value.norm()).collect());
    }
    Some(get_projection(values))
}

/// The rows to show of so many, spread evenly
pub(super) fn choose_rows(count: usize) -> Vec<usize> {
    if count <= MAX_LINES {
        return (0..count).collect();
    }
    vec![0, count / 2, count - 1]
}

/// What the other axes are at in a row, but those with a single point
fn get_settings(axes: &[(&'static str, &Axis)], row: usize) -> Vec<Setting> {
    let mut settings = Vec::new();
    let mut rest = row;
    // the innermost changes first from row to row
    for (name, axis) in axes.iter().rev() {
        let count = axis.values.len();
        if count > 1 {
            settings.insert(
                0,
                Setting {
                    name: (*name).to_owned(),
                    value: axis.values[rest % count],
                    unit: get_sweep_unit(name).to_owned(),
                },
            );
        }
        rest /= count;
    }
    settings
}

/// The fitted curve at each point, where the fits are the parameters of one of the tuner's models
fn get_curve(fits: &Fits, points: &[f64]) -> Option<Vec<f64>> {
    // `Box<dyn Fn>`, as each model is a closure of a type of its own
    let get_value: Box<dyn Fn(f64) -> f64> =
        if let Some(parameters) = find_values(fits, resonator::PARAMETERS) {
            Box::new(move |x| resonator::get_s21(x, &parameters).norm())
        } else if let Some(parameters) = find_values(fits, oscillation::DECAYING_COSINE) {
            Box::new(move |x| oscillation::get_decaying_cosine(x / MICROSECOND, &parameters))
        } else if let Some(parameters) = find_values(fits, oscillation::COSINE) {
            Box::new(move |x| oscillation::get_cosine(x, &parameters))
        } else {
            let parameters = find_values(fits, decay::EXPONENTIAL_DECAY)?;
            Box::new(move |x| decay::get_exponential_decay(x / MICROSECOND, &parameters))
        };
    let curve: Vec<f64> = points.iter().map(|x| get_value(*x)).collect();
    curve.iter().all(|value| value.is_finite()).then_some(curve)
}

/// The fits' values of the names, if they have all of them
fn find_values<const COUNT: usize>(fits: &Fits, names: [&str; COUNT]) -> Option<[f64; COUNT]> {
    let mut values = [0.0; COUNT];
    for (value, name) in values.iter_mut().zip(names) {
        *value = fits.get(name)?.value;
    }
    Some(values)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use num_complex::Complex64;
    use qrace_tuner::{Error, Fit};

    use super::*;

    /// A dataset of q1's readout over the axes, outermost first, as `measure` gives each point
    fn get_dataset(axes: &[(&str, Vec<f64>)], values: Vec<f64>) -> Dataset {
        let mut dataset = Dataset::default();
        let mut names = Vec::new();
        for (name, points) in axes {
            let name = format!("{name}q1");
            let axis = Axis {
                values: points.clone(),
                attributes: Default::default(),
            };
            dataset.axes.insert(name.clone(), axis);
            names.push(name);
        }
        let values = values.into_iter().map(Complex64::from).collect();
        let variable = Variable {
            axes: names,
            values: Values::Complex(values),
            attributes: Default::default(),
        };
        dataset.variables.insert("yq1".to_owned(), variable);
        dataset
    }

    /// The fits of the names and values, each with an error of 0.5
    fn get_fits(values: &[(&str, f64)]) -> Fits {
        let mut fits = Fits::new();
        for (name, value) in values {
            let fit = Fit {
                value: *value,
                error: Some(0.5),
            };
            fits.insert((*name).to_owned(), fit);
        }
        fits
    }

    /// What a node found of q1
    fn get_result(node: &str, dataset: Dataset, fits: Result<Fits, Error>) -> ElementResult {
        let run = NodeRun {
            dataset,
            fits: BTreeMap::from([("q1".to_owned(), fits)]),
        };
        get_results(node, &run).remove(0)
    }

    #[test]
    fn a_rabi_oscillation_has_its_curve() {
        let amplitudes = vec![0.0, 0.1, 0.2, 0.3];
        let parameters = [0.5, 2.5, std::f64::consts::PI, 0.5];
        let measured: Vec<f64> = (amplitudes.iter())
            .map(|x| oscillation::get_cosine(*x, &parameters))
            .collect();
        let mut fits: Vec<_> = oscillation::COSINE.into_iter().zip(parameters).collect();
        fits.push(("amp180", 0.2));

        let dataset = get_dataset(&[("mw_amplitudes", amplitudes)], measured.clone());
        let result = get_result("rabi_oscillations", dataset, Ok(get_fits(&fits)));

        let sweep = result.sweep.expect("a sweep");
        assert_eq!(sweep.lines[0].at, []);
        let fitted = sweep.lines[0].fitted.as_ref().expect("a curve");
        for (fitted, measured) in fitted.iter().zip(measured) {
            assert!((fitted - measured).abs() < 1e-9);
        }
        let amplitude = &result.values[0];
        assert_eq!(amplitude.name, "amp180");
        assert_eq!(amplitude.stored_as.as_deref(), Some("rxy:amp180"));
    }

    #[test]
    fn a_decay_is_given_in_seconds() {
        let delays = vec![0.0, 20e-6, 40e-6];
        let measured: Vec<f64> = (delays.iter()).map(|x: &f64| (-x / 20e-6).exp()).collect();
        let fits = [
            ("amplitude", 1.0),
            ("tau", 20.0),
            ("offset", 0.0),
            ("time", 20.0),
        ];

        let dataset = get_dataset(&[("delays", delays)], measured);
        let result = get_result("t1", dataset, Ok(get_fits(&fits)));

        let time = result.values.iter().find(|value| value.name == "time");
        let time = time.expect("a time");
        assert_eq!((time.value, time.unit.as_str()), (20.0 * MICROSECOND, "s"));
        let sweep = result.sweep.expect("a sweep");
        let fitted = sweep.lines[0].fitted.as_ref().expect("a curve");
        assert!((fitted[1] - (-1.0_f64).exp()).abs() < 1e-9);
    }

    #[test]
    fn a_coupler_has_values_with_units_and_no_lists() {
        let fits = [
            ("cz_pulse_duration", 268e-9),
            ("cz_phase", 183.0),
            ("cz_points[0]", 1.0),
        ];

        let result = get_result("cz_calibration", Dataset::default(), Ok(get_fits(&fits)));

        let mut values = Vec::new();
        for value in &result.values {
            values.push((value.name.as_str(), value.value, value.unit.as_str()));
        }
        let expected = [("cz_phase", 183.0, "°"), ("cz_pulse_duration", 268e-9, "s")];
        assert_eq!(values, expected);
        assert_eq!(result.sweep, None);
    }

    #[test]
    fn what_a_couplers_current_does_has_its_units() {
        let fits = [("I0", 2e-3), ("asymmetry", 0.1), ("fmax", 8e9)];

        let result = get_result(
            "coupler_dc_spectroscopy",
            Dataset::default(),
            Ok(get_fits(&fits)),
        );

        let units: Vec<&str> = (result.values.iter())
            .map(|value| value.unit.as_str())
            .collect();
        assert_eq!(units, ["A", "", "Hz"]);
    }

    #[test]
    fn of_many_lines_three_are_shown() {
        let repetitions: Vec<f64> = (1..=5).map(f64::from).collect();
        let axes = [
            ("X_repetitions", repetitions),
            ("mw_amplitudes", vec![0.1, 0.2]),
        ];

        let dataset = get_dataset(&axes, (0..10).map(f64::from).collect());
        let result = get_result("n_rabi_oscillations", dataset, Ok(Fits::new()));

        let sweep = result.sweep.expect("a sweep");
        let shown: Vec<f64> = sweep.lines.iter().map(|line| line.at[0].value).collect();
        assert_eq!(shown, [1.0, 3.0, 5.0]);
        assert!(sweep.lines.iter().all(|line| line.measured.len() == 2));
        assert!(sweep.lines.iter().all(|line| line.fitted.is_none()));
    }

    #[test]
    fn a_failure_says_why_and_shows_what_was_measured() {
        let axes = [("ro_frequencies", vec![6e9, 6.1e9])];
        let error = Error::analysis_failed("no dip");

        let result = get_result(
            "resonator_spectroscopy",
            get_dataset(&axes, vec![1.0, 0.9]),
            Err(error.clone()),
        );

        assert_eq!(result.error, Some(error.to_string()));
        assert_eq!(result.values, []);
        let sweep = result.sweep.expect("a sweep");
        assert_eq!(sweep.unit, "Hz");
        assert_eq!(sweep.lines[0].measured, [1.0, 0.9]);
    }
}
