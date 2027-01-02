// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! What opens the keys of jobs of encrypted projects, which `qrace-runner start` gives its child
//! processes over their standard input

use std::env;
use std::os::fd::AsFd;

use crate::libs::crypto::KeyPair;
use crate::libs::supervisor::read_line;

/// The env variable that tells a child process that the first line of its standard input is a key
pub const KEY_GIVEN_ENV: &str = "QRACE_RUNNER_IS_JOB_KEY_GIVEN";

/// The pair that `qrace-runner start` gave this process, or none if it was started otherwise
pub fn read_given() -> Result<Option<KeyPair>, String> {
    if env::var_os(KEY_GIVEN_ENV).is_none_or(|value| value != "1") {
        return Ok(None);
    }
    let describe = |error: &dyn std::fmt::Display| format!("cannot read the key of jobs: {error}");
    // not through `Stdin`, which would read ahead
    let input = std::io::stdin().as_fd().try_clone_to_owned();
    let input = input.map_err(|error| describe(&error))?;
    let line = read_line(std::fs::File::from(input)).map_err(|error| describe(&error))?;
    let pair = KeyPair::read_private(&line).map_err(|error| describe(&error))?;
    Ok(Some(pair))
}
