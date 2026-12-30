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

//! What a circuit's cal blocks and defcals do on the device's frames, as much of it as the
//! device's limits are on

use serde::{Deserialize, Serialize};

/// What is done on a frame
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PulseOperation {
    /// A waveform played
    Play {
        frame: String,
        /// its samples, one each sample time
        num_samples: u64,
        /// the largest magnitude of its samples
        peak: f64,
        /// the sum of its samples' squared magnitudes times the sample time
        energy: f64,
    },
    /// The frequency, in hertz, the frame is moved to
    FrequencySetting { frame: String, frequency: f64 },
    /// An acquisition, for the duration in seconds
    Capture { frame: String, duration: f64 },
    /// Another use of a frame, as a shift of its phase
    FrameUse { frame: String },
}

impl PulseOperation {
    /// The name of the frame it is done on
    pub fn frame(&self) -> &str {
        match self {
            Self::Play { frame, .. }
            | Self::FrequencySetting { frame, .. }
            | Self::Capture { frame, .. }
            | Self::FrameUse { frame } => frame,
        }
    }
}

/// What a circuit's cal blocks and defcals do on the device's frames
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PulseUse {
    /// in the order the circuit does it
    pub operations: Vec<PulseOperation>,
    /// the seconds they take in a shot: each block its longest frame
    pub duration: f64,
}
