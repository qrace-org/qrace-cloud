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

//! Times written as the Python backend writes them

use chrono::{DateTime, Timelike, Utc};

/// The time now in UTC as an ISO string ending in Z, as `utc_now_str`
pub fn utc_now_str() -> String {
    format_utc(Utc::now())
}

/// A time in UTC as Python's `isoformat`, with Z for its offset: six digits of a second's
/// fraction, or none where it is zero
pub fn format_utc(time: DateTime<Utc>) -> String {
    let whole = time.format("%Y-%m-%dT%H:%M:%S");
    match time.nanosecond() / 1_000 {
        0 => format!("{whole}Z"),
        micros => format!("{whole}.{micros:06}Z"),
    }
}
