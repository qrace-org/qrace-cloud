// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! What a backend finds wrong with circuits.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// One thing wrong with circuits, and where in them it is as far as that is known.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Fault {
    /// What is wrong, for a person to read.
    pub message: String,
    /// The place of the circuit among those of the job, from 0. Left out if no single one is at fault.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_index: Option<u64>,
    /// The line of its program, from 1, if it is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    /// The column of that line, from 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u64>,
}

impl From<String> for Fault {
    fn from(message: String) -> Self {
        Self {
            message,
            ..Self::default()
        }
    }
}
