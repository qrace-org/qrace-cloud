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
//! Keeps `include/qrace_cloud.h` in step with the Rust source.

use std::env;
use std::fs;
use std::path::Path;

/// Set to any value to rewrite the header instead of checking it.
const UPDATE_VARIABLE: &str = "QRACE_CLOUD_UPDATE_HEADER";
const HEADER_PATH: &str = "include/qrace_cloud.h";

#[test]
fn the_header_matches_the_source() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config = cbindgen::Config::from_file(crate_dir.join("cbindgen.toml")).unwrap();
    let mut generated = Vec::new();
    cbindgen::Builder::new()
        .with_crate(crate_dir)
        .with_config(config)
        .generate()
        .expect("the source should be valid input for cbindgen")
        .write(&mut generated);
    let generated = String::from_utf8(generated).unwrap();
    let header_path = crate_dir.join(HEADER_PATH);

    if env::var_os(UPDATE_VARIABLE).is_some() {
        fs::write(&header_path, &generated).unwrap();
        return;
    }

    let header = fs::read_to_string(&header_path).unwrap_or_default();
    assert!(
        header == generated,
        "{HEADER_PATH} is out of date; run `{UPDATE_VARIABLE}=1 cargo test -p qrace-cloud-ffi --test header`"
    );
}
