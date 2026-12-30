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

//! The frames a device publishes for its pulse-level jobs, named after their ports: each
//! qubit's drive and readout, and each coupler's flux

use qrace_backend_config::device_parameters::FrameKind;

/// A frame the device publishes, its qubits by the numbers in their ids
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: FrameKind,
    pub qubit_ids: Vec<i64>,
}

impl Frame {
    /// The frame of the name, e.g. q12_drive, q12_readout or q12_q13_coupler; none if it is
    /// not a frame's name
    pub fn from_name(name: &str) -> Option<Self> {
        let parts: Vec<&str> = name.split('_').collect();
        let (kind, qubits) = match parts[..] {
            [qubit, "drive"] => (FrameKind::Drive, vec![qubit]),
            [qubit, "readout"] => (FrameKind::Readout, vec![qubit]),
            [parent, child, "coupler"] => (FrameKind::Coupler, vec![parent, child]),
            _ => return None,
        };
        let mut qubit_ids = Vec::new();
        for qubit in qubits {
            qubit_ids.push(parse_id(qubit)?);
        }
        Some(Self { kind, qubit_ids })
    }

    /// Whether the name is a frame's, its qubits' ids written as the hardware config writes
    /// them, in two digits at least
    pub fn is_canonical(name: &str) -> bool {
        if Self::from_name(name).is_none() {
            return false;
        }
        for part in name.split('_') {
            if let Some(digits) = part.strip_prefix('q')
                && !is_padded(digits)
            {
                return false;
            }
        }
        true
    }
}

/// The word that ends the names of the frames of the kind
pub(crate) fn get_kind_name(kind: FrameKind) -> &'static str {
    match kind {
        FrameKind::Drive => "drive",
        FrameKind::Readout => "readout",
        FrameKind::Coupler => "coupler",
    }
}

/// The number of a qubit's id, `q` and digits; one too large to hold is the largest
fn parse_id(qubit: &str) -> Option<i64> {
    let digits = qubit.strip_prefix('q')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(digits.parse().unwrap_or(i64::MAX))
}

/// Whether an id's digits are two, or more without a leading zero
fn is_padded(digits: &str) -> bool {
    digits.len() == 2 || (digits.len() > 2 && !digits.starts_with('0'))
}
