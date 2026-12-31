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

//! Errors as Python's `repr` writes exceptions, as the Python backend recorded them

/// An error as Python's `repr` writes the exception of the name
pub fn repr_of(name: &str, message: &str) -> String {
    let quote = if message.contains('\'') && !message.contains('"') {
        '"'
    } else {
        '\''
    };
    let escaped = message
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(quote, &format!("\\{quote}"));
    format!("{name}({quote}{escaped}{quote})")
}
