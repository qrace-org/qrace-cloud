// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! What a job measured, read from its file one measurement at a time. A file may be larger than the memory has room for.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::Path;

use npyz::NpyFile;
use num_complex::Complex64;
use serde::Deserialize;
use zip::ZipArchive;
use zip::read::ZipFile;

use super::error::JobError;
use crate::libs::crypto::{JobKey, JobPart, SealedReader};

/// The file of an archive that describes the others, as `qrace-control` writes it.
const DESCRIPTION_FILE: &str = "dataset.json";
const MAX_DESCRIPTION_BYTES: u64 = 64 << 20;
/// As many as a picture of a cloud of points shows.
const MAX_POINTS: u64 = 2_000;
/// The longest trace of a readout module has 16,384.
const MAX_TRACE: u64 = 1 << 15;
/// How many letters of a circuit's name are told.
const MAX_NAME: usize = 100;

/// A measurement of a circuit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurement {
    /// That of the variable in the file, as `circuit0_measurement1`.
    pub name: String,
    /// The name of the circuit, or how it begins, and its place in the job from 0.
    pub circuit: String,
    pub circuit_index: usize,
    /// The number in the name of the qubit, as 12 of `q12`.
    pub qubit: i64,
    /// The classical bit that it is measured into.
    pub clbit: u64,
}

/// What was measured: a point of the plane for each shot, their mean, or a signal over time.
#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub i: Vec<f32>,
    pub q: Vec<f32>,
    /// How many there are in the file.
    pub count: u64,
    /// Each so many-th of them is here, from the first on.
    pub stride: u64,
    /// The seconds between two values of a signal over time.
    pub step: Option<f64>,
}

/// What a file says of itself, as far as this needs it.
#[derive(Deserialize)]
struct Description {
    attributes: Header,
    variables: BTreeMap<String, Variable>,
}

#[derive(Deserialize)]
struct Header {
    circuits: Vec<Circuit>,
}

#[derive(Deserialize)]
struct Circuit {
    name: String,
    /// The qubit and the classical bit of each.
    measurements: Vec<(i64, u64)>,
}

#[derive(Deserialize)]
struct Variable {
    axes: Vec<String>,
}

/// Where a file is read from: any place of it.
trait Source: Read + Seek {}

impl<T: Read + Seek> Source for T {}

/// Lists the measurements in the file of a job, in the order in which they were made.
///
/// # Errors
///
/// Fails if the file is not one of a runner of this cloud's time.
pub fn list_measurements(path: &Path, key: Option<&JobKey>) -> Result<Vec<Measurement>, JobError> {
    let description = read_description(&mut open(path, key)?)?;
    let circuits = description.attributes.circuits.into_iter().enumerate();
    Ok(circuits
        .flat_map(|(circuit_index, circuit)| {
            // It is there again for each measurement.
            let circuit_name: String = circuit.name.chars().take(MAX_NAME).collect();
            let measurements = circuit.measurements.into_iter().enumerate();
            measurements
                .map(move |(place, (qubit, clbit))| Measurement {
                    name: format!("circuit{circuit_index}_measurement{place}"),
                    circuit: circuit_name.clone(),
                    circuit_index,
                    qubit,
                    clbit,
                })
                .collect::<Vec<_>>()
        })
        .collect())
}

/// Reads a measurement from the file of a job. Of many shots it takes some, evenly spread.
///
/// # Errors
///
/// Fails if there is no such measurement, or if the file cannot be read.
pub fn read_measurement(path: &Path, key: Option<&JobKey>, name: &str) -> Result<Signal, JobError> {
    let mut archive = open(path, key)?;
    let description = read_description(&mut archive)?;
    let variable = description.variables.get(name);
    let variable = variable.ok_or(JobError::NotFound("measurement"))?;
    let time_axis = variable.axes.iter().find(|axis| axis.starts_with("time_"));
    let step = time_axis.map(|axis| read_step(&mut archive, axis));
    let step = step.transpose()?;

    let values = NpyFile::new(find_file(&mut archive, &format!("{name}.npy"))?)?;
    let count = values.len();
    let max = if step.is_some() {
        MAX_TRACE
    } else {
        MAX_POINTS
    };
    let stride = count.div_ceil(max).max(1);
    let values = values.data::<Complex64>().map_err(io::Error::other)?;
    let mut signal = Signal {
        i: Vec::new(),
        q: Vec::new(),
        count,
        stride,
        step,
    };
    for value in values.step_by(usize::try_from(stride).unwrap_or(usize::MAX)) {
        let value = value?;
        // As exact as a picture needs them, and half as long.
        #[expect(clippy::cast_possible_truncation)]
        let (i, q) = (value.re as f32, value.im as f32);
        signal.i.push(i);
        signal.q.push(q);
    }
    Ok(signal)
}

/// Opens the file of a job, which is encrypted if the job has a key.
fn open(path: &Path, key: Option<&JobKey>) -> Result<ZipArchive<Box<dyn Source>>, JobError> {
    let file = File::open(path)?;
    let source: Box<dyn Source> = match key {
        Some(key) => {
            let sealed = key.open_file(JobPart::Measurements, file.metadata()?.len());
            let sealed = sealed.map_err(|_| get_unreadable())?;
            Box::new(SealedReader::new(file, sealed))
        }
        None => Box::new(file),
    };
    ZipArchive::new(source).map_err(|_| get_unreadable())
}

/// Finds one of the files that it holds.
fn find_file<'a>(
    archive: &'a mut ZipArchive<Box<dyn Source>>,
    name: &str,
) -> Result<ZipFile<'a, Box<dyn Source>>, JobError> {
    archive.by_name(name).map_err(|_| get_unreadable())
}

/// Reads what it says of itself.
fn read_description(archive: &mut ZipArchive<Box<dyn Source>>) -> Result<Description, JobError> {
    let mut text = String::new();
    find_file(archive, DESCRIPTION_FILE)?
        .take(MAX_DESCRIPTION_BYTES)
        .read_to_string(&mut text)?;
    serde_json::from_str(&text).map_err(|_| get_unreadable())
}

/// The seconds between the first two times of an axis.
fn read_step(archive: &mut ZipArchive<Box<dyn Source>>, axis: &str) -> Result<f64, JobError> {
    let times = NpyFile::new(find_file(archive, &format!("{axis}.npy"))?)?;
    let times = times.data::<f64>().map_err(io::Error::other)?;
    let times = times.take(2).collect::<Result<Vec<_>, _>>()?;
    Ok(times.last().unwrap_or(&0.0) - times.first().unwrap_or(&0.0))
}

fn get_unreadable() -> JobError {
    JobError::Conflict("the file of this job can only be downloaded".to_owned())
}

#[cfg(test)]
mod tests {
    use qrace_control::dataset::{self, Attributes, Axis, Dataset, Values};
    use serde_json::json;

    use super::*;

    #[test]
    fn measurements_are_listed_as_they_were_made() {
        let (_folder, path) = write_file(3);

        let measurements = list_measurements(&path, None).unwrap();

        let last = measurements.last().unwrap();
        let names: Vec<_> = measurements.iter().map(|each| each.name.as_str()).collect();
        assert_eq!(names, ["circuit0_measurement0", "circuit1_measurement0"]);
        assert_eq!(
            (last.circuit.as_str(), last.qubit, last.clbit),
            ("trace", 4, 1)
        );
    }

    #[test]
    fn many_shots_are_thinned_out() {
        let (_folder, path) = write_file(12_000);

        let signal = read_measurement(&path, None, "circuit0_measurement0").unwrap();

        assert_eq!((signal.count, signal.stride), (12_000, 6));
        assert_eq!(signal.i.len(), 2_000);
        assert_eq!((signal.i[1], signal.q[1]), (6.0, -6.0));
        assert_eq!(signal.step, None);
    }

    #[test]
    fn a_signal_over_time_has_its_step() {
        let (_folder, path) = write_file(3);

        let signal = read_measurement(&path, None, "circuit1_measurement0").unwrap();

        assert_eq!((signal.count, signal.step), (2, Some(1e-9)));
    }

    #[test]
    fn what_is_not_there_is_not_read() {
        let (folder, path) = write_file(3);
        let other = folder.path().join("other.npz");
        std::fs::write(&other, "all of it").unwrap();

        let missing = read_measurement(&path, None, "shot").unwrap_err();
        let unreadable = list_measurements(&other, None).unwrap_err();

        assert!(matches!(missing, JobError::NotFound(_)), "{missing}");
        assert!(matches!(unreadable, JobError::Conflict(_)), "{unreadable}");
    }

    /// A file as a runner writes it: a circuit whose shots were kept, and one whose signal was.
    fn write_file(shots: u32) -> (tempfile::TempDir, std::path::PathBuf) {
        let axis = |values| Axis {
            values,
            attributes: Attributes::new(),
        };
        let variable = |axis: &str, values: Vec<Complex64>| dataset::Variable {
            axes: vec![axis.to_owned()],
            values: Values::Complex(values),
            attributes: Attributes::new(),
        };
        let points = (0..shots).map(|shot| Complex64::new(shot.into(), -f64::from(shot)));
        let signal = vec![Complex64::new(0.5, 0.0); 2];
        let circuits = json!([
            {"name": "bell", "num_clbits": 1, "measurements": [[2, 0]]},
            {"name": "trace", "num_clbits": 2, "measurements": [[4, 1]]},
        ]);
        let file = Dataset {
            attributes: Attributes::from([("circuits".to_owned(), circuits)]),
            axes: [
                ("shot".to_owned(), axis((0..shots).map(f64::from).collect())),
                ("time_2ns".to_owned(), axis(vec![0.0, 1e-9])),
            ]
            .into(),
            variables: [
                (
                    "circuit0_measurement0".to_owned(),
                    variable("shot", points.collect()),
                ),
                (
                    "circuit1_measurement0".to_owned(),
                    variable("time_2ns", signal),
                ),
            ]
            .into(),
        };
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("job.npz");
        dataset::write_npz(&file, &path).unwrap();
        (folder, path)
    }
}
