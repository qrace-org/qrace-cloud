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

//! The results file: a dataset in one `.npz` file, which numpy opens
//!
//! It has a variable for each measurement, named `circuit0_measurement1` by their places in
//! the job and in the circuit, over the axis `shot`, or over none where the shots are
//! averaged. A trace is over a time in seconds, and has a `frequency` in Hz and a `start` in
//! seconds. The circuit's
//! name, the qubit and the bit are its attributes.

use std::path::Path;

use indexmap::IndexMap;
use num_complex::Complex64;
use qrace_control::dataset::{self, Attributes, Axis, Dataset as File, Values, Variable};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::libs::circuits::{CircuitReadout, get_experiment_name};
use crate::libs::crypto::{JobKey, JobPart};
use crate::libs::results::job::{Acquisitions, Dataset, QuantumJob};
use crate::libs::results::{MeasLevel, MeasReturn, ResultsError, invalid};

const SHOT_AXIS: &str = "shot";
const FREQUENCY: &str = "frequency";
const START: &str = "start";
/// the seconds between two values of a trace
const SAMPLE_TIME: f64 = 1e-9;

/// The file's own attributes: the job and how it was measured
#[derive(Serialize, Deserialize)]
struct Header {
    job_id: String,
    // empty in a file of an older version
    #[serde(default)]
    device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    twin_of: Option<String>,
    tuid: String,
    meas_level: MeasLevel,
    meas_return: String,
    shots: u64,
    circuits: Vec<CircuitReadout>,
}

/// Saves the job to a results file, over any file there
pub fn save_job(job: &QuantumJob, path: &Path) -> Result<(), ResultsError> {
    Ok(dataset::write_npz(&get_dataset(job)?, path)?)
}

/// Saves the job as [`save_job`] does, encrypted with its key from the first byte on
pub fn save_sealed_job(job: &QuantumJob, path: &Path, key: &JobKey) -> Result<(), ResultsError> {
    let content = Zeroizing::new(dataset::to_npz(&get_dataset(job)?)?);
    std::fs::write(path, key.seal_file(JobPart::Measurements, &content))?;
    Ok(())
}

/// Reads the job of a results file
pub fn read_job(path: &Path) -> Result<QuantumJob, ResultsError> {
    read_dataset(dataset::read_npz(path)?)
}

/// Reads the job of a results file that [`save_sealed_job`] wrote
pub fn read_sealed_job(path: &Path, key: &JobKey) -> Result<QuantumJob, ResultsError> {
    let content = key.open_file(JobPart::Measurements, &std::fs::read(path)?)?;
    read_dataset(dataset::from_npz(&content)?)
}

/// The job as a dataset
fn get_dataset(job: &QuantumJob) -> Result<File, ResultsError> {
    let mut file = File {
        attributes: get_attributes(job)?,
        ..File::default()
    };
    for (place, (readout, dataset)) in job.readouts.iter().zip(job.results.values()).enumerate() {
        for (&channel, acquisitions) in dataset {
            let (axes, values) = add_values(&mut file, acquisitions);
            let variable = Variable {
                axes,
                values: Values::Complex(values),
                attributes: describe_measurement(readout, channel, acquisitions)?,
            };
            file.variables
                .insert(get_variable_name(place, channel), variable);
        }
    }
    Ok(file)
}

/// The job of a dataset that [`get_dataset`] made
fn read_dataset(mut file: File) -> Result<QuantumJob, ResultsError> {
    let header = read_header(&file)?;
    let mut results = IndexMap::new();
    for (place, readout) in header.circuits.iter().enumerate() {
        let mut dataset = Dataset::new();
        for (channel, _) in (0..).zip(&readout.measurements) {
            let name = get_variable_name(place, channel);
            let variable = file.variables.remove(&name);
            let variable = variable.ok_or_else(|| invalid(format!("the file has no {name}")))?;
            dataset.insert(channel, read_acquisitions(&name, variable)?);
        }
        results.insert(get_experiment_name(&readout.name, place + 1), dataset);
    }
    Ok(QuantumJob {
        tuid: header.tuid,
        meas_return: MeasReturn::from_name(&header.meas_return)?,
        meas_level: header.meas_level,
        readouts: header.circuits,
        job_id: header.job_id,
        device: header.device,
        twin_of: header.twin_of,
        results,
        shots: header.shots,
    })
}

/// How the job ran, as the file's attributes
fn get_attributes(job: &QuantumJob) -> Result<Attributes, ResultsError> {
    let header = Header {
        job_id: job.job_id.clone(),
        device: job.device.clone(),
        twin_of: job.twin_of.clone(),
        tuid: job.tuid.clone(),
        meas_level: job.meas_level,
        meas_return: job.meas_return.get_name().to_owned(),
        shots: job.shots,
        circuits: job.readouts.clone(),
    };
    // through JSON, which the attributes of a dataset are
    let attributes = serde_json::to_value(header).and_then(serde_json::from_value);
    attributes.map_err(|error| invalid(error.to_string()))
}

/// How the job of the file ran
fn read_header(file: &File) -> Result<Header, ResultsError> {
    let attributes = serde_json::to_value(&file.attributes).and_then(serde_json::from_value);
    attributes.map_err(|error| invalid(error.to_string()))
}

/// The name of the variable that holds a measurement of a circuit
fn get_variable_name(circuit: usize, channel: u32) -> String {
    format!("circuit{circuit}_measurement{channel}")
}

/// Which circuit, qubit and bit a measurement is of, and what its trace needs to be integrated
fn describe_measurement(
    readout: &CircuitReadout,
    channel: u32,
    acquisitions: &Acquisitions,
) -> Result<Attributes, ResultsError> {
    let measurement = readout.measurements.get(channel as usize).ok_or_else(|| {
        invalid(format!(
            "circuit {} has no measurement {channel}",
            readout.name
        ))
    })?;
    let mut attributes = Attributes::from([
        ("circuit".to_owned(), json!(readout.name)),
        ("qubit".to_owned(), json!(measurement.qubit_id)),
        ("clbit".to_owned(), json!(measurement.clbit)),
    ]);
    if let Acquisitions::Trace {
        frequency, start, ..
    } = acquisitions
    {
        attributes.insert(FREQUENCY.to_owned(), json!(frequency));
        attributes.insert(START.to_owned(), json!(start));
    }
    Ok(attributes)
}

/// The names of the axes and the values of a channel's acquisitions. An axis that is new to
/// the file is added to it
fn add_values(file: &mut File, acquisitions: &Acquisitions) -> (Vec<String>, Vec<Complex64>) {
    match acquisitions {
        Acquisitions::PerShot(points) => {
            let shots = (0..points.len()).map(|shot| shot as f64).collect();
            add_axis(file, SHOT_AXIS, shots);
            (vec![SHOT_AXIS.to_owned()], points.clone())
        }
        Acquisitions::Averaged(point) => (Vec::new(), vec![*point]),
        Acquisitions::Trace { values, .. } => {
            // traces of different lengths have different axes
            let name = format!("time_{}ns", values.len());
            let times = (0..values.len()).map(|sample| sample as f64 * SAMPLE_TIME);
            add_axis(file, &name, times.collect());
            (vec![name], values.clone())
        }
    }
}

/// Adds an axis to the file, unless it has it
fn add_axis(file: &mut File, name: &str, values: Vec<f64>) {
    let axis = Axis {
        values,
        attributes: Attributes::new(),
    };
    file.axes.entry(name.to_owned()).or_insert(axis);
}

/// The acquisitions a variable was written from
fn read_acquisitions(name: &str, variable: Variable) -> Result<Acquisitions, ResultsError> {
    let Values::Complex(values) = variable.values else {
        return Err(invalid(format!("{name} is not complex")));
    };
    let get_number = |name| variable.attributes.get(name).and_then(Value::as_f64);
    if let (Some(frequency), Some(start)) = (get_number(FREQUENCY), get_number(START)) {
        return Ok(Acquisitions::Trace {
            values,
            frequency,
            start,
        });
    }
    match (variable.axes.first(), values.first()) {
        (Some(_), _) => Ok(Acquisitions::PerShot(values)),
        (None, Some(&point)) => Ok(Acquisitions::Averaged(point)),
        (None, None) => Err(invalid(format!("{name} is empty"))),
    }
}
