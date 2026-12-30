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
//! The example C program, built with `cc` and run.

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn a_c_program_starts_a_cloud_and_uses_it() {
    let scratch = tempfile::tempdir().unwrap();
    let library = get_library();
    let library_dir = library.parent().unwrap();
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let program = scratch.path().join("cloud");
    // A port that was free a moment ago.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    let compiled = Command::new("cc")
        .args(["-Wall", "-Wextra", "-Werror", "-pedantic"])
        .arg(crate_dir.join("examples/cloud.c"))
        .arg("-I")
        .arg(crate_dir.join("include"))
        .arg("-L")
        .arg(library_dir)
        .arg("-lqrace_cloud_ffi")
        .arg(format!("-Wl,-rpath,{}", library_dir.display()))
        .arg("-o")
        .arg(&program)
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&compiled.stderr);
    assert!(compiled.status.success(), "{errors}");
    let ran = Command::new(&program)
        .arg(scratch.path())
        .arg(port.to_string())
        .output()
        .unwrap();

    let printed = String::from_utf8_lossy(&ran.stdout);
    let errors = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success(), "{printed}{errors}");
    assert!(printed.contains("\"name\":\"Bell pairs\""), "{printed}");
    assert!(
        printed.contains("refused: there is no project"),
        "{printed}"
    );
    assert!(printed.contains("stopped"), "{printed}");
}

/// The shared library cargo built for this test: the newest of those it put in a folder the test's
/// executable is in, or in that folder's `build/qrace-cloud-ffi/*/out`, where cargo builds a
/// package's libraries without copying them out.
fn get_library() -> PathBuf {
    let name = format!(
        "{}qrace_cloud_ffi{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    let executable = std::env::current_exe().unwrap();
    let mut candidates = Vec::new();
    for folder in executable.ancestors().skip(1) {
        candidates.push(folder.join(&name));
        if let Ok(builds) = fs::read_dir(folder.join("build/qrace-cloud-ffi")) {
            candidates.extend(
                builds
                    .flatten()
                    .map(|build| build.path().join("out").join(&name)),
            );
        }
    }
    let mut newest = None;
    for path in candidates {
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        newest = newest.max(Some((modified, path)));
    }
    let (_, path) = newest.expect("cargo builds the shared library for the tests");
    path
}
