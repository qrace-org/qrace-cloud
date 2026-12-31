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

//! The measures of a run, and how they compare with the baseline recorded on the same machine
//!
//! A measure's name ends in its unit, which says which way is better: less of `s`, `ms`
//! and `MiB`, more of a rate, `/s`.

use std::path::Path;

/// How much worse than the baseline a measure may be
const ALLOWED_WORSENING: f64 = 0.10;
/// A worsening this small is noise however large it is relative to the baseline
const NOISE_FLOORS: [(&str, f64); 3] = [("ms", 0.5), ("s", 0.05), ("MiB", 5.0)];

/// The measures of a run, in the order they were taken
pub type Measures = Vec<(String, f64)>;

/// The median of each measure over the runs
pub fn medians(runs: &[Measures]) -> Measures {
    runs[0]
        .iter()
        .map(|(name, _)| {
            let mut values: Vec<f64> = runs
                .iter()
                .filter_map(|run| run.iter().find(|(other, _)| other == name))
                .map(|(_, value)| *value)
                .collect();
            values.sort_by(f64::total_cmp);
            (name.clone(), values[values.len() / 2])
        })
        .collect()
}

/// The measures of a baseline file
pub fn read(file: &Path) -> Measures {
    let text = std::fs::read_to_string(file)
        .unwrap_or_else(|error| panic!("{}: {error}; record one first", file.display()));
    text.lines()
        .skip(1)
        .filter_map(|line| line.rsplit_once(','))
        .map(|(name, value)| (name.to_owned(), value.parse().expect("a number")))
        .collect()
}

/// Writes the measures as a baseline file
pub fn write(file: &Path, measures: &Measures) {
    let mut text = String::from("measure,value\n");
    for (name, value) in measures {
        text.push_str(&format!("{name},{value:.3}\n"));
    }
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
    std::fs::write(file, text).expect("the measures written");
}

/// The measures of the run worse than the baseline allows, each with both values
pub fn worse(baseline: &Measures, run: &Measures) -> Vec<String> {
    run.iter()
        .filter_map(|(name, value)| {
            let (_, base) = baseline.iter().find(|(other, _)| other == name)?;
            let worsening = if name.ends_with("/s") {
                base - value
            } else {
                value - base
            };
            let floor = NOISE_FLOORS
                .iter()
                .find(|(unit, _)| name.ends_with(&format!(" {unit}")))
                .map_or(0.0, |(_, floor)| *floor);
            (worsening > base.abs() * ALLOWED_WORSENING && worsening > floor)
                .then(|| format!("{name}: {value:.3} against {base:.3}"))
        })
        .collect()
}

/// Prints the run beside the baseline
pub fn print(baseline: &Measures, run: &Measures) {
    println!("{:48}{:>14}{:>14}", "", "baseline", "this run");
    for (name, value) in run {
        let base = baseline
            .iter()
            .find(|(other, _)| other == name)
            .map_or_else(|| "-".to_owned(), |(_, base)| format!("{base:.3}"));
        println!("{name:48}{base:>14}{value:>14.3}");
    }
}
