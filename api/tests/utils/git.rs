// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Git itself, as someone has it on their computer.

use std::fs::File;
use std::path::Path;
use std::process::Command;

/// Runs git in a folder, without the settings of whoever runs the tests, and gives what it says.
pub fn run_git(folder: &Path, arguments: &[&str]) -> String {
    run(make_command(folder), arguments)
}

/// Makes the commits that a file in the folder of a repository describes, as `git fast-import` reads them.
pub fn import_commits(folder: &Path, file: &str) {
    let mut command = make_command(folder);
    command.stdin(File::open(folder.join(file)).unwrap());
    run(command, &["fast-import", "--quiet"]);
}

/// Git in a folder, without the settings of whoever runs the tests.
fn make_command(folder: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(folder)
        .args(["-c", "user.name=ada", "-c", "user.email="])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    command
}

/// Runs it, and gives what it says.
fn run(mut command: Command, arguments: &[&str]) -> String {
    let output = command.args(arguments).output().expect("git is there");
    let told = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "git {arguments:?}: {told}");
    String::from_utf8(output.stdout).unwrap()
}
