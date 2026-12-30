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

//! Times as SQLAlchemy keeps them: naive UTC, in SQLite as `YYYY-MM-DD HH:MM:SS.ffffff`

use chrono::{DateTime, NaiveDateTime, Utc};

/// how SQLite keeps a time, six digits to the second's fraction
const FORMAT: &str = "%Y-%m-%d %H:%M:%S%.6f";

/// The time as SQLite keeps it
pub fn to_sqlite(time: DateTime<Utc>) -> String {
    time.naive_utc().format(FORMAT).to_string()
}

/// Reads a time SQLite keeps
pub fn from_sqlite(text: &str) -> Result<DateTime<Utc>, chrono::ParseError> {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S%.f").map(|naive| naive.and_utc())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_keeps_six_digits_of_its_seconds_fraction() {
        let time = from_sqlite("2030-01-02 03:04:05").unwrap();

        assert_eq!(to_sqlite(time), "2030-01-02 03:04:05.000000");
        assert_eq!(from_sqlite(&to_sqlite(time)), Ok(time));
    }
}
