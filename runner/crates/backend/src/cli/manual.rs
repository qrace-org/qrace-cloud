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
//! The manual and the completions, written from the description of the arguments

use std::path::Path;
use std::process::ExitCode;

use clap::CommandFactory;
use clap_complete::Shell;

use super::args::Cli;

/// Prints the script that completes the commands in a shell
pub fn print_completions(shell: Shell) -> Result<ExitCode, String> {
    clap_complete::generate(
        shell,
        &mut Cli::command(),
        "qrace-backend",
        &mut std::io::stdout(),
    );
    Ok(ExitCode::SUCCESS)
}

/// Writes a page for the program and one for each command, as `qrace-backend-start.1`
pub fn write_manual(folder: &Path) -> Result<ExitCode, String> {
    clap_mangen::generate_to(Cli::command(), folder)
        .map(|()| ExitCode::SUCCESS)
        .map_err(|error| format!("cannot write to {}: {error}", folder.display()))
}
