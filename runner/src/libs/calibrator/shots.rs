// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! What single shots say: how often a qubit was in each state, and where its shots lie in the IQ plane

use num_complex::Complex64;
use qrace_tuner::Fits;
use qrace_tuner::fit::discriminant::Sectors;
use qrace_tuner::fit::{Dataset, Values, Variable};
use qrace_tuner::nodes::Node;
use serde::{Deserialize, Serialize};

use super::results::{Line, Setting, Sweep, choose_rows, get_sweep_unit};

/// The most shots of each state that are shown: more would only lie over one another
const MAX_SHOTS: usize = 100;
/// What the tuner gives as the interleaved gate of the sequences without one
const NO_GATE: f64 = -1.0;
/// The values that say where the three states' boundaries meet, and the angle of each from there
const SECTORS: [&str; 5] = [
    "centroid_I",
    "centroid_Q",
    "omega_01",
    "omega_12",
    "omega_20",
];

/// Shots of a qubit that was prepared in each state
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shots {
    pub states: Vec<StateShots>,
    /// lines, each from a point to another, that part the states
    pub boundaries: Vec<[[f64; 2]; 2]>,
}

/// Shots of a qubit that was prepared in a state
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateShots {
    pub state: u8,
    /// I and Q of each
    pub points: Vec<[f64; 2]>,
}

/// How often a qubit was in a state, over the last of what is swept. Of a coupler, it is the qubit that
/// shows best what its CZ does
pub(super) fn get_shares(
    node: &Node,
    dataset: &Dataset,
    element: &str,
    fits: Option<&Fits>,
) -> Option<Sweep> {
    let (qubit, state) = find_shown_state(node.name, dataset, element)?;
    let variable = dataset.variables.get(&format!("y{qubit}"))?;
    let axes = get_axes(dataset, variable, qubit)?;
    let [outer @ .., (row_name, rows), (name, points), (_, shots)] = axes.as_slice() else {
        return None;
    };
    let states = read_states(variable)?;
    let mut blocks: Vec<&[u8]> = states
        .chunks_exact(rows.len() * points.len() * shots.len())
        .collect();
    // the seeds draw random sequences of the same kinds, whose mean is what matters
    if !outer.iter().any(|(name, _)| *name == "seeds") {
        let place = find_current(outer, fits) + find_working_point(variable, fits);
        blocks = vec![*blocks.get(place)?];
    }

    let shown: Vec<(usize, u8)> = if rows.len() == 1 {
        vec![(0, 0), (0, 1), (0, 2)]
    } else {
        let rows = choose_rows(rows.len());
        rows.into_iter().map(|row| (row, state)).collect()
    };
    let mut lines = Vec::new();
    for (row, state) in shown {
        let first = row * points.len();
        let places = first..first + points.len();
        lines.push(Line {
            at: get_settings(state, row_name, rows, row),
            measured: places
                .map(|place| get_share(&blocks, place, shots.len(), state))
                .collect(),
            fitted: None,
        });
    }
    Some(Sweep {
        name: (*name).to_owned(),
        unit: get_sweep_unit(name).to_owned(),
        points: points.to_vec(),
        lines,
        qubit: Some(qubit.to_owned()),
    })
}

/// The shots that the boundaries between a qubit's states were found from
pub(super) fn get_shots(
    node: &Node,
    dataset: &Dataset,
    qubit: &str,
    fits: Option<&Fits>,
) -> Option<Shots> {
    if !node.keeps_shots {
        return None;
    }
    let variable = dataset.variables.get(&format!("y{qubit}"))?;
    let values = get_finite_values(variable)?;
    let axes = get_axes(dataset, variable, qubit)?;
    let (_, states) = axes.iter().find(|(name, _)| *name == "qubit_states")?;
    let (_, shots) = axes.last()?;
    let amplitudes = axes.iter().find(|(name, _)| *name == "ro_amplitudes");
    let mut blocks = values.chunks_exact(states.len() * shots.len());
    let block = match (amplitudes, fits) {
        (Some((_, amplitudes)), Some(fits)) => {
            let best = fits.get("pulse_amp")?.value;
            blocks.nth(amplitudes.iter().position(|amplitude| *amplitude == best)?)?
        }
        // of those that could not be told apart, the strongest readout.
        // My grace is sufficient for you, for my power is made perfect in weakness. (2 Corinthians 12:9)
        _ => blocks.last()?,
    };

    let mut shown = Vec::new();
    for (state, shots) in states.iter().zip(block.chunks_exact(shots.len())) {
        let points = shots.iter().take(MAX_SHOTS);
        shown.push(StateShots {
            state: *state as u8,
            points: points.map(|shot| [shot.re, shot.im]).collect(),
        });
    }
    Some(Shots {
        states: shown,
        boundaries: fits.map_or_else(Vec::new, |fits| get_boundaries(fits, block)),
    })
}

/// The qubit that is shown of a node, and the state it is looked for in. None if it has no shares to show
fn find_shown_state<'a>(
    node: &str,
    dataset: &'a Dataset,
    element: &'a str,
) -> Option<(&'a str, u8)> {
    match node {
        "randomized_benchmarking" => Some((element, 0)),
        "cz_rb" => Some((find_qubit(dataset, element, "target")?, 0)),
        // the pulse takes the control out of 1, be it to 0 or to 2
        "cz_chevron" | "cz_parametrization" => Some((find_qubit(dataset, element, "control")?, 1)),
        "cz_calibration" | "cz_local_phases" => Some((find_qubit(dataset, element, "target")?, 1)),
        _ => None,
    }
}

/// The coupler's qubit of the role, `control` or `target`
fn find_qubit<'a>(dataset: &'a Dataset, coupler: &str, role: &str) -> Option<&'a str> {
    for (name, variable) in &dataset.variables {
        let get_text = |field: &str| variable.attributes.get(field)?.as_str();
        if get_text("coupler") == Some(coupler) && get_text("role") == Some(role) {
            return name.strip_prefix('y');
        }
    }
    None
}

/// The name and the points of each of the variable's axes, the outermost first
fn get_axes<'a>(
    dataset: &'a Dataset,
    variable: &'a Variable,
    qubit: &str,
) -> Option<Vec<(&'a str, &'a [f64])>> {
    let mut axes = Vec::new();
    for axis in &variable.axes {
        let points = &dataset.axes.get(axis)?.values;
        axes.push((axis.strip_suffix(qubit)?, points.as_slice()));
    }
    Some(axes)
}

/// The state that each shot of the variable is read as
fn read_states(variable: &Variable) -> Option<Vec<u8>> {
    let values = get_finite_values(variable)?;
    let sectors = get_sectors(|name| variable.attributes.get(name)?.as_f64())?;
    Some(values.iter().map(|shot| sectors.get_state(*shot)).collect())
}

/// The variable's shots, if each is a number that can be drawn
fn get_finite_values(variable: &Variable) -> Option<&[Complex64]> {
    let Values::Complex(values) = &variable.values else {
        return None;
    };
    values.iter().all(|shot| shot.is_finite()).then_some(values)
}

/// The boundaries between three states, from the value of each name
fn get_sectors(get_value: impl Fn(&str) -> Option<f64>) -> Option<Sectors> {
    let mut values = [0.0; SECTORS.len()];
    for (value, name) in values.iter_mut().zip(SECTORS) {
        *value = get_value(name)?;
    }
    let [i, q, omegas @ ..] = values;
    Some(Sectors {
        centroid: Complex64::new(i, q),
        omegas,
    })
}

/// The place of the coupler's current that was found, where a node tries several, or the first
fn find_current(axes: &[(&str, &[f64])], fits: Option<&Fits>) -> usize {
    let find = || {
        let found = fits?.get("parking_current")?.value;
        let (_, currents) = axes.iter().find(|(name, _)| *name == "dc_currents")?;
        currents.iter().position(|current| *current == found)
    };
    find().unwrap_or(0)
}

/// The place of the CZ's working point that was found, among those that were tried, or the first
fn find_working_point(variable: &Variable, fits: Option<&Fits>) -> usize {
    let find = || {
        let found = fits?.get("cz_pulse_frequency")?.value;
        let coupler = variable.attributes.get("coupler_state")?;
        let tried = coupler.get("cz_working_frequencies")?.as_array()?;
        (tried.iter()).position(|frequency| frequency.as_f64() == Some(found))
    };
    find().unwrap_or(0)
}

/// What sets a line apart: the state that is looked for, and what else is swept
fn get_settings(state: u8, name: &str, rows: &[f64], row: usize) -> Vec<Setting> {
    let mut settings = vec![Setting {
        name: "state".to_owned(),
        value: f64::from(state),
        unit: String::new(),
    }];
    let is_without_gate = name == "interleaved_cliffords" && rows[row] == NO_GATE;
    if rows.len() > 1 && !is_without_gate {
        settings.push(Setting {
            name: name.to_owned(),
            value: rows[row],
            unit: get_sweep_unit(name).to_owned(),
        });
    }
    settings
}

/// How many of the shots at a place of all the blocks, each with `count` shots, were in the state
fn get_share(blocks: &[&[u8]], place: usize, count: usize, state: u8) -> f64 {
    let mut found = 0;
    for block in blocks {
        let shots = &block[place * count..][..count];
        found += shots.iter().filter(|shot| **shot == state).count();
    }
    found as f64 / (blocks.len() * count) as f64
}

/// The lines that part the states, long enough to leave the shots behind
fn get_boundaries(fits: &Fits, shots: &[Complex64]) -> Vec<[[f64; 2]; 2]> {
    let get_value = |name: &str| fits.get(name).map(|fit| fit.value);
    let get_reach = |from: Complex64| {
        let distances = shots.iter().map(|shot| (shot - from).norm());
        2.0 * distances.fold(0.0, f64::max)
    };
    if let Some(sectors) = get_sectors(get_value) {
        let start = sectors.centroid;
        let reach = get_reach(start);
        return sectors
            .omegas
            .map(|angle| {
                get_line(
                    start,
                    start + Complex64::from_polar(reach, angle.to_radians()),
                )
            })
            .to_vec();
    }
    let (Some(a), Some(b), Some(offset)) = (
        get_value("lda_coef_0"),
        get_value("lda_coef_1"),
        get_value("lda_intercept"),
    ) else {
        return Vec::new();
    };
    // the line a·I + b·Q + offset = 0, from where it is nearest to the middle of the shots
    let normal = Complex64::new(a, b);
    let middle = shots.iter().sum::<Complex64>() / shots.len() as f64;
    let height = a * middle.re + b * middle.im + offset;
    let foot = middle - normal * height / normal.norm_sqr();
    let along = normal * Complex64::i() / normal.norm() * get_reach(foot);
    vec![get_line(foot - along, foot + along)]
}

/// A line between two points
fn get_line(from: Complex64, to: Complex64) -> [[f64; 2]; 2] {
    [[from.re, from.im], [to.re, to.im]]
}

#[cfg(test)]
mod tests {
    use qrace_tuner::Fit;
    use qrace_tuner::fit::{Attributes, Axis};
    use qrace_tuner::nodes::Graph;
    use serde_json::json;

    use super::*;

    /// A shot in the middle of each state's sector
    const SHOTS: [Complex64; 3] = [
        Complex64::new(1.0, 1.0),
        Complex64::new(-1.0, 1.0),
        Complex64::new(0.0, -1.0),
    ];

    /// The boundaries of [`SHOTS`], from the origin up, down to the left, and down to the right
    fn get_sector_fields() -> Attributes {
        let values = [0.0, 0.0, 90.0, 210.0, 330.0].map(Into::into);
        let names = SECTORS.map(ToOwned::to_owned);
        names.into_iter().zip(values).collect()
    }

    /// Adds a qubit's shots, each read as the state given, over the axes, outermost first
    fn add_qubit(
        dataset: &mut Dataset,
        qubit: &str,
        axes: &[(&str, &[f64])],
        states: &[usize],
        attributes: Attributes,
    ) {
        let mut names = Vec::new();
        for (name, points) in axes {
            let name = format!("{name}{qubit}");
            let axis = Axis {
                values: points.to_vec(),
                attributes: Attributes::new(),
            };
            dataset.axes.insert(name.clone(), axis);
            names.push(name);
        }
        let variable = Variable {
            axes: names,
            values: Values::Complex(states.iter().map(|state| SHOTS[*state]).collect()),
            attributes,
        };
        dataset.variables.insert(format!("y{qubit}"), variable);
    }

    /// The fits of the names and values
    fn get_fits(values: &[(&str, f64)]) -> Fits {
        let mut fits = Fits::new();
        for (name, value) in values {
            let fit = Fit {
                value: *value,
                error: None,
            };
            fits.insert((*name).to_owned(), fit);
        }
        fits
    }

    fn get_node(name: &str) -> &'static Node {
        Graph::default().get_node(name).unwrap()
    }

    /// What sets each line of a sweep apart, as `state 1, control_ons 0`
    fn describe_lines(sweep: &Sweep) -> Vec<String> {
        let mut lines = Vec::new();
        for line in &sweep.lines {
            let settings = line.at.iter();
            let words: Vec<_> = settings
                .map(|at| format!("{} {}", at.name, at.value))
                .collect();
            lines.push(words.join(", "));
        }
        lines
    }

    #[test]
    fn random_sequences_have_the_mean_of_their_seeds() {
        let axes: [(&str, &[f64]); 4] = [
            ("seeds", &[0.0, 1.0]),
            ("interleaved_cliffords", &[-1.0]),
            ("number_of_cliffords", &[0.0, 8.0]),
            ("shots", &[0.0, 1.0]),
        ];
        let mut dataset = Dataset::default();
        let states = [0, 0, 0, 1, 0, 0, 1, 2];
        add_qubit(&mut dataset, "q1", &axes, &states, get_sector_fields());

        let node = get_node("randomized_benchmarking");
        let sweep = get_shares(node, &dataset, "q1", None).expect("a sweep");

        assert_eq!(sweep.name, "number_of_cliffords");
        assert_eq!(sweep.qubit.as_deref(), Some("q1"));
        assert_eq!(describe_lines(&sweep), ["state 0", "state 1", "state 2"]);
        let shares: Vec<_> = sweep
            .lines
            .iter()
            .map(|line| line.measured.clone())
            .collect();
        assert_eq!(shares, [[1.0, 0.25], [0.0, 0.5], [0.0, 0.25]]);
    }

    #[test]
    fn a_cz_shows_the_working_point_that_was_found() {
        let axes: [(&str, &[f64]); 5] = [
            ("dc_currents", &[0.0]),
            ("cz_working_indices", &[0.0, 1.0]),
            ("control_ons", &[0.0, 1.0]),
            ("ramsey_phases", &[0.0, 180.0]),
            ("shots", &[0.0]),
        ];
        let mut attributes = get_sector_fields();
        attributes.insert("coupler".to_owned(), json!("q1_q2"));
        attributes.insert("role".to_owned(), json!("target"));
        let working_points = json!({"cz_working_frequencies": [3e8, 4e8]});
        attributes.insert("coupler_state".to_owned(), working_points);
        let mut dataset = Dataset::default();
        let states = [0, 0, 0, 0, 1, 0, 0, 1];
        add_qubit(&mut dataset, "q2", &axes, &states, attributes);

        let fits = get_fits(&[("cz_pulse_frequency", 4e8)]);
        let node = get_node("cz_calibration");
        let sweep = get_shares(node, &dataset, "q1_q2", Some(&fits)).expect("a sweep");

        assert_eq!(sweep.qubit.as_deref(), Some("q2"));
        let lines = ["state 1, control_ons 0", "state 1, control_ons 1"];
        assert_eq!(describe_lines(&sweep), lines);
        assert_eq!(sweep.lines[0].measured, [1.0, 0.0]);
        assert_eq!(sweep.lines[1].measured, [0.0, 1.0]);
    }

    #[test]
    fn a_cz_shows_the_current_that_was_found() {
        let axes: [(&str, &[f64]); 4] = [
            ("dc_currents", &[1e-3, 2e-3]),
            ("cz_frequencies", &[3e8]),
            ("cz_amplitudes", &[0.1, 0.2]),
            ("shots", &[0.0]),
        ];
        let mut attributes = get_sector_fields();
        attributes.insert("coupler".to_owned(), json!("q1_q2"));
        attributes.insert("role".to_owned(), json!("control"));
        let mut dataset = Dataset::default();
        add_qubit(&mut dataset, "q2", &axes, &[0, 0, 0, 1], attributes);

        let fits = get_fits(&[("parking_current", 2e-3)]);
        let node = get_node("cz_parametrization");
        let sweep = get_shares(node, &dataset, "q1_q2", Some(&fits)).expect("a sweep");

        assert_eq!(sweep.lines[1].measured, [0.0, 1.0]);
    }

    #[test]
    fn a_readout_shows_the_shots_at_its_best_amplitude() {
        let shots: Vec<f64> = (0..150).map(f64::from).collect();
        let axes: [(&str, &[f64]); 4] = [
            ("ro_amplitudes", &[0.1, 0.2]),
            ("qubit_states", &[0.0, 1.0]),
            ("ro_frequencies", &[6e9]),
            ("shots", &shots),
        ];
        let weak = [2; 300];
        let strong = [[0; 150], [1; 150]].concat();
        let mut dataset = Dataset::default();
        let states = [&weak[..], &strong].concat();
        add_qubit(&mut dataset, "q1", &axes, &states, Attributes::new());

        // it is in 1 where I is below 0
        let fits = get_fits(&[
            ("pulse_amp", 0.2),
            ("lda_coef_0", -2.0),
            ("lda_coef_1", 0.0),
            ("lda_intercept", 0.0),
        ]);
        let node = get_node("ro_amplitude_two_state_optimization");
        let shots = get_shots(node, &dataset, "q1", Some(&fits)).expect("shots");

        assert_eq!(shots.states[0].points, vec![[1.0, 1.0]; MAX_SHOTS]);
        assert_eq!(shots.states[1].points, vec![[-1.0, 1.0]; MAX_SHOTS]);
        assert_eq!(shots.boundaries, [[[0.0, 3.0], [0.0, -1.0]]]);
    }

    #[test]
    fn three_states_are_parted_by_lines_from_where_they_meet() {
        let axes: [(&str, &[f64]); 2] = [("qubit_states", &[0.0, 1.0, 2.0]), ("shots", &[0.0])];
        let mut dataset = Dataset::default();
        add_qubit(&mut dataset, "q1", &axes, &[0, 1, 2], Attributes::new());
        let fits = get_fits(&[
            ("centroid_I", 0.0),
            ("centroid_Q", 0.0),
            ("omega_01", 90.0),
            ("omega_12", 210.0),
            ("omega_20", 330.0),
        ]);

        let node = get_node("three_state_discrimination");
        let found = get_shots(node, &dataset, "q1", Some(&fits)).expect("shots");
        let failed = get_shots(node, &dataset, "q1", None).expect("shots");

        assert_eq!(found.boundaries.len(), 3);
        let [start, end] = found.boundaries[0];
        assert_eq!(start, [0.0, 0.0]);
        assert!(end[0].abs() < 1e-9 && end[1] > 1.0, "{end:?}");
        assert_eq!(failed.states, found.states);
        assert_eq!(failed.boundaries, Vec::<[[f64; 2]; 2]>::new());
    }
}
