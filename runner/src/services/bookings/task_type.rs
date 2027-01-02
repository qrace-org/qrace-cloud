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

//! What a device is booked for

use serde::Serialize;

/// A kind of work that runs in a booking
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskType {
    /// jobs of circuits
    Ordinary,
    /// calibrations by those who the booking is for, which nothing of others may disturb
    Calibration,
}

impl TaskType {
    pub(crate) const ALL: [Self; 2] = [Self::Ordinary, Self::Calibration];

    /// The word for it, in the table and the API
    pub fn name(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::Calibration => "calibration",
        }
    }

    /// The one that a word is for, if there is any
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}
