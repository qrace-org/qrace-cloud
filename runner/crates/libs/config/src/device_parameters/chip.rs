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

//! The true parameters of a simulated chip, which its calibration does not see

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value;

use super::config::{NOT_NEGATIVE, PhaseDirection, format_list, to_phase_direction, validate};
use crate::lax::{Fields, coerce_at, to_float, to_int};
use crate::pyjson::float_repr;
use crate::{ErrorDetail, Loc, ValidationError};

/// A simulated chip's transmon
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChipQubit {
    /// of the transition from |0> to |1>, in hertz
    pub frequency: f64,
    pub anharmonicity: f64,
    pub rabi_frequency: f64,
    pub t1: f64,
    pub t2: f64,
    pub phase_direction: Option<PhaseDirection>,
}

/// A simulated chip's readout resonator
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChipResonator {
    pub frequency: f64,
    pub dispersive_shift: f64,
    pub bare_frequency: f64,
    pub critical_amplitude: f64,
    pub internal_quality: f64,
    pub coupling_quality: f64,
}

/// A simulated chip's coupler, a flux-tunable transmon between two qubits
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChipCoupler {
    pub max_frequency: f64,
    pub anharmonicity: f64,
    pub asymmetry: f64,
    pub t1: Option<f64>,
    pub t2: Option<f64>,
    pub couplings: IndexMap<String, f64>,
    pub flux_offset: f64,
    pub flux_per_current: f64,
    pub flux_per_amplitude: f64,
}

/// A simulated chip: a resonator by its qubit's id, a coupler by its qubits', e.g. q12_q13
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChipConfig {
    pub qubits: IndexMap<String, ChipQubit>,
    pub resonators: IndexMap<String, ChipResonator>,
    pub couplers: IndexMap<String, ChipCoupler>,
    pub readout_noise: f64,
    pub should_simulate_static_zz: bool,
    pub noise_seed: Option<i64>,
    pub flux_phase_bins: i64,
}

/// A simulated device's section of the runner config
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SimulatorConfig {
    pub chip: ChipConfig,
}

impl ChipConfig {
    /// The chip of a JSON table
    pub fn from_value(value: &Value) -> Result<Self, ValidationError> {
        validate("ChipConfig", |errors| Self::read(value, Vec::new(), errors))?.ok_or_else(|| {
            ValidationError::value("ChipConfig", "Input should be a valid dictionary")
        })
    }

    /// Reads the chip; none where anything in it is invalid
    fn read(value: &Value, loc: Vec<Loc>, errors: &mut Vec<ErrorDetail>) -> Option<Self> {
        let before = errors.len();
        let chip = Self::read_fields(&mut Fields::new(value, loc.clone(), errors));
        if errors.len() > before {
            return None;
        }
        match chip.check_elements() {
            Ok(()) => Some(chip),
            Err(message) => {
                push_value_error(errors, loc, message);
                None
            }
        }
    }

    /// Reads each field, standing in a default for one that is invalid, which is noted
    fn read_fields(fields: &mut Fields) -> Self {
        // the fields are read, and their errors listed, in the order written here
        let chip = Self {
            qubits: read_elements(fields, "qubits", read_chip_qubit),
            resonators: read_elements(fields, "resonators", read_chip_resonator),
            couplers: fields
                .read_optional_map("couplers", |value, loc, errors, _| {
                    read_chip_coupler(value, loc, errors)
                })
                .unwrap_or_default(),
            readout_noise: read_readout_noise(fields),
            should_simulate_static_zz: fields.read_bool_or("should_simulate_static_zz", true),
            noise_seed: read_noise_seed(fields),
            flux_phase_bins: read_flux_phase_bins(fields),
        };
        fields.refuse_extra(&[
            "qubits",
            "resonators",
            "couplers",
            "readout_noise",
            "should_simulate_static_zz",
            "noise_seed",
            "flux_phase_bins",
        ]);
        chip
    }

    /// Requires a resonator for each qubit, and the qubits of each coupler
    fn check_elements(&self) -> Result<(), String> {
        let mut unread: Vec<&String> = self
            .qubits
            .keys()
            .filter(|qubit| !self.resonators.contains_key(*qubit))
            .collect();
        unread.sort();
        if !unread.is_empty() {
            return Err(format!(
                "the qubits {} have no resonator",
                format_list(&unread)
            ));
        }
        for (name, coupler) in &self.couplers {
            self.check_coupler(name, coupler)?;
        }
        Ok(())
    }

    /// Requires the coupler to be named for the two of the chip's qubits that it couples
    fn check_coupler(&self, name: &str, coupler: &ChipCoupler) -> Result<(), String> {
        let mut named: Vec<&str> = name.split('_').collect();
        named.sort_unstable();
        let mut coupled: Vec<&str> = coupler.couplings.keys().map(String::as_str).collect();
        coupled.sort_unstable();
        if named != coupled {
            return Err(format!(
                "the coupler {name} is not named for the qubits it couples, {}",
                format_list(&coupler.couplings.keys().collect::<Vec<_>>())
            ));
        }
        let mut missing: Vec<&String> = coupler
            .couplings
            .keys()
            .filter(|qubit| !self.qubits.contains_key(*qubit))
            .collect();
        missing.sort();
        if !missing.is_empty() {
            return Err(format!(
                "the coupler {name} couples qubits {} the chip lacks",
                format_list(&missing)
            ));
        }
        Ok(())
    }
}

impl SimulatorConfig {
    /// The simulator section of a JSON table
    pub fn from_value(value: &Value) -> Result<Self, ValidationError> {
        validate("SimulatorConfig", |errors| {
            Self::read(value, Vec::new(), errors)
        })?
        .ok_or_else(|| {
            ValidationError::value("SimulatorConfig", "Input should be a valid dictionary")
        })
    }

    /// Reads the section; none where anything in it is invalid
    pub(crate) fn read(
        value: &Value,
        loc: Vec<Loc>,
        errors: &mut Vec<ErrorDetail>,
    ) -> Option<Self> {
        if let Some(message) = find_retired_key_message(value) {
            push_value_error(errors, loc, message);
            return None;
        }
        let before = errors.len();
        let chip = find_chip_table(value, loc.clone(), errors);
        let mut chip_loc = loc;
        chip_loc.push("chip".into());
        let chip = ChipConfig::read(chip?, chip_loc, errors)?;
        if errors.len() != before {
            return None;
        }
        Some(Self { chip })
    }
}

/// Notes why a model as a whole is refused
fn push_value_error(errors: &mut Vec<ErrorDetail>, loc: Vec<Loc>, message: impl std::fmt::Display) {
    errors.push(ErrorDetail {
        kind: "value_error",
        loc,
        msg: format!("Value error, {message}"),
        input: None,
    });
}

/// The elements of a table that must be there, those that are valid
fn read_elements<T>(
    fields: &mut Fields,
    name: &str,
    read: impl Fn(&Value, Vec<Loc>, &mut Vec<ErrorDetail>) -> Option<T>,
) -> IndexMap<String, T> {
    // notes that it is missing, which reading it as a map does not
    fields.read_required::<()>(name, |_| Ok(()));
    fields
        .read_optional_map(name, |value, loc, errors, _| read(value, loc, errors))
        .unwrap_or_default()
}

/// Reads a transmon; none where anything in it is invalid
fn read_chip_qubit(
    value: &Value,
    loc: Vec<Loc>,
    errors: &mut Vec<ErrorDetail>,
) -> Option<ChipQubit> {
    let before = errors.len();
    let qubit = read_qubit_fields(&mut Fields::new(value, loc.clone(), errors));
    if errors.len() > before {
        return None;
    }
    if qubit.t2 > 2.0 * qubit.t1 {
        let message = format!(
            "t2 {} is longer than twice t1 {}",
            float_repr(qubit.t2),
            float_repr(qubit.t1)
        );
        push_value_error(errors, loc, message);
        return None;
    }
    Some(qubit)
}

/// Reads each field of a transmon
fn read_qubit_fields(fields: &mut Fields) -> ChipQubit {
    let qubit = ChipQubit {
        frequency: read_positive(fields, "frequency"),
        anharmonicity: fields
            .read_required("anharmonicity", to_float)
            .unwrap_or_default(),
        rabi_frequency: read_positive(fields, "rabi_frequency"),
        t1: read_positive(fields, "t1"),
        t2: read_positive(fields, "t2"),
        phase_direction: match fields.get("phase_direction") {
            Some(Value::Null) | None => None,
            Some(_) => fields.read_optional("phase_direction", to_phase_direction),
        },
    };
    fields.refuse_extra(&[
        "frequency",
        "anharmonicity",
        "rabi_frequency",
        "t1",
        "t2",
        "phase_direction",
    ]);
    qubit
}

/// Reads a readout resonator; none where anything in it is invalid
fn read_chip_resonator(
    value: &Value,
    loc: Vec<Loc>,
    errors: &mut Vec<ErrorDetail>,
) -> Option<ChipResonator> {
    if let Some(table) = value.as_object()
        && (table.contains_key("amplitude") || table.contains_key("phase"))
    {
        let message = "a resonator takes no amplitude or phase since its chip is \
                       tergite-twin's; see https://qrace-org.github.io/qrace-cloud/latest/runner/configuration.html";
        push_value_error(errors, loc, message);
        return None;
    }
    let before = errors.len();
    let resonator = read_resonator_fields(&mut Fields::new(value, loc, errors));
    (errors.len() == before).then_some(resonator)
}

/// Reads each field of a readout resonator
fn read_resonator_fields(fields: &mut Fields) -> ChipResonator {
    let resonator = ChipResonator {
        frequency: read_positive(fields, "frequency"),
        dispersive_shift: fields
            .read_required("dispersive_shift", to_float)
            .unwrap_or_default(),
        bare_frequency: read_positive(fields, "bare_frequency"),
        critical_amplitude: read_positive(fields, "critical_amplitude"),
        internal_quality: read_positive(fields, "internal_quality"),
        coupling_quality: read_positive(fields, "coupling_quality"),
    };
    fields.refuse_extra(&[
        "frequency",
        "dispersive_shift",
        "bare_frequency",
        "critical_amplitude",
        "internal_quality",
        "coupling_quality",
    ]);
    resonator
}

/// Reads a coupler; none where anything in it is invalid
fn read_chip_coupler(
    value: &Value,
    loc: Vec<Loc>,
    errors: &mut Vec<ErrorDetail>,
) -> Option<ChipCoupler> {
    let before = errors.len();
    let coupler = read_coupler_fields(&mut Fields::new(value, loc, errors));
    (errors.len() == before).then_some(coupler)
}

/// Reads each field of a coupler
fn read_coupler_fields(fields: &mut Fields) -> ChipCoupler {
    let coupler = ChipCoupler {
        max_frequency: read_positive(fields, "max_frequency"),
        anharmonicity: fields
            .read_required("anharmonicity", to_float)
            .unwrap_or_default(),
        asymmetry: read_asymmetry(fields),
        t1: read_time(fields, "t1"),
        t2: read_time(fields, "t2"),
        couplings: read_couplings(fields),
        flux_offset: fields.read_float_or("flux_offset", 0.0),
        flux_per_current: fields.read_float_or("flux_per_current", 0.0),
        flux_per_amplitude: fields
            .read_required("flux_per_amplitude", to_float)
            .unwrap_or_default(),
    };
    fields.refuse_extra(&[
        "max_frequency",
        "anharmonicity",
        "asymmetry",
        "t1",
        "t2",
        "couplings",
        "flux_offset",
        "flux_per_current",
        "flux_per_amplitude",
    ]);
    coupler
}

/// The standard deviation of the readout's noise, which may not be negative
fn read_readout_noise(fields: &mut Fields) -> f64 {
    let readout_noise = fields
        .read_required("readout_noise", to_float)
        .unwrap_or_default();
    if readout_noise < 0.0 || readout_noise.is_nan() {
        fields.note_failure(
            "readout_noise",
            "greater_than_equal",
            NOT_NEGATIVE.to_owned(),
        );
    }
    readout_noise
}

/// The seed of the noise, if one is given
fn read_noise_seed(fields: &mut Fields) -> Option<i64> {
    match fields.get("noise_seed") {
        Some(Value::Null) | None => None,
        Some(_) => fields.read_optional("noise_seed", to_int),
    }
}

/// The number of bins of the flux's phase: 0, or 4 to 2^20
fn read_flux_phase_bins(fields: &mut Fields) -> i64 {
    let flux_phase_bins = fields
        .read_optional("flux_phase_bins", to_int)
        .unwrap_or(64);
    if flux_phase_bins < 0 {
        fields.note_failure(
            "flux_phase_bins",
            "greater_than_equal",
            NOT_NEGATIVE.to_owned(),
        );
    } else if flux_phase_bins > 1 << 20 {
        fields.note_failure(
            "flux_phase_bins",
            "less_than_equal",
            "Input should be less than or equal to 1048576".to_owned(),
        );
    } else if (1..4).contains(&flux_phase_bins) {
        fields.note_value_error(
            "flux_phase_bins",
            format!("flux_phase_bins {flux_phase_bins} is neither 0 nor at least 4"),
        );
    }
    flux_phase_bins
}

/// What to say of a simulator section with a key of the simulators that are gone
fn find_retired_key_message(section: &Value) -> Option<&'static str> {
    let table = section.as_object()?;
    if table.contains_key("seed") {
        Some(
            "a simulator section's seed is its chip's noise_seed, under \
             [simulator.chip]; see https://qrace-org.github.io/qrace-cloud/latest/runner/configuration.html",
        )
    } else if table.contains_key("readout_iq") || table.contains_key("readout_noise") {
        Some(
            "a simulator section takes a chip, its readout_iq and readout_noise \
             going with the QuTiP simulators; see https://qrace-org.github.io/qrace-cloud/latest/runner/configuration.html",
        )
    } else {
        None
    }
}

/// The section's chip, which must be all it has
fn find_chip_table<'v>(
    section: &'v Value,
    loc: Vec<Loc>,
    errors: &mut Vec<ErrorDetail>,
) -> Option<&'v Value> {
    let mut fields = Fields::new(section, loc, errors);
    fields.read_required::<()>("chip", |_| Ok(()));
    fields.refuse_extra(&["chip"]);
    fields.get("chip")
}

/// A float above 0
fn read_positive(fields: &mut Fields, name: &str) -> f64 {
    let value = fields.read_required(name, to_float);
    check_positive(fields, name, value)
}

/// Notes a value that is not above 0; 0 stands in for one that is missing
fn check_positive(fields: &mut Fields, name: &str, value: Option<f64>) -> f64 {
    if let Some(value) = value
        && (value.is_nan() || value <= 0.0)
    {
        fields.note_failure(
            name,
            "greater_than",
            "Input should be greater than 0".to_owned(),
        );
    }
    value.unwrap_or_default()
}

/// A coupler's asymmetry, from 0 to 1
fn read_asymmetry(fields: &mut Fields) -> f64 {
    let asymmetry = fields.read_float_or("asymmetry", 0.0);
    if !(0.0..=1.0).contains(&asymmetry) {
        let (kind, msg) = if asymmetry > 1.0 {
            ("less_than_equal", "Input should be less than or equal to 1")
        } else {
            ("greater_than_equal", NOT_NEGATIVE)
        };
        fields.note_failure("asymmetry", kind, msg.to_owned());
    }
    asymmetry
}

/// A decay time of a coupler, which may be left out
fn read_time(fields: &mut Fields, name: &str) -> Option<f64> {
    let value = match fields.get(name) {
        Some(Value::Null) | None => None,
        Some(_) => fields.read_optional(name, to_float),
    };
    check_positive(fields, name, value);
    value
}

/// How strongly a coupler couples each of its two qubits
fn read_couplings(fields: &mut Fields) -> IndexMap<String, f64> {
    fields.read_required::<()>("couplings", |_| Ok(()));
    let couplings = fields.read_optional_map("couplings", |value, loc, errors, _| {
        coerce_at(value, loc, errors, |value| {
            let coupling = to_float(value)?;
            if coupling > 0.0 {
                Ok(coupling)
            } else {
                Err(("greater_than", "Input should be greater than 0".to_owned()))
            }
        })
    });
    if let Some(couplings) = &couplings
        && couplings.len() != 2
    {
        let message = format!(
            "a coupler couples two qubits, not {}",
            format_list(&couplings.keys().collect::<Vec<_>>())
        );
        fields.note_value_error("couplings", message);
    }
    couplings.unwrap_or_default()
}
