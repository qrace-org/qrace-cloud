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

//! What the generator of wrappers writes for this crate is what is checked in: `abi.json`, and
//! the low layer of each language in `bindings/`.

use std::env;
use std::path::{Path, PathBuf};

use qrace_control_bindgen::files::{GeneratedFile, find_changed_files, find_leftover_files};
use qrace_control_bindgen::files::{remove_leftover_files, write_files};
use qrace_control_bindgen::languages::{Language, generate};
use qrace_control_bindgen::{get_abi_file, read_abi};

/// Set to any value to write what is generated instead of checking it.
const UPDATE_VARIABLE: &str = "QRACE_CLOUD_UPDATE_BINDINGS";
const UPDATE_COMMAND: &str =
    "QRACE_CLOUD_UPDATE_BINDINGS=1 cargo test -p qrace-cloud-ffi --test bindings";
/// What the name of every function of the C ABI starts with.
const PREFIX: &str = "qrace_cloud_";
/// The languages with a wrapper, each with its folder below `bindings/`.
const WRAPPERS: [(Language, &str); 8] = [
    (Language::Cpp, "cpp"),
    (Language::CSharp, "csharp"),
    (Language::Dart, "dart"),
    (Language::Java, "java"),
    (Language::JavaScript, "javascript"),
    (Language::R, "r"),
    (Language::Ruby, "ruby"),
    (Language::Swift, "swift"),
];

#[test]
fn what_is_generated_matches_the_source() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let abi = read_abi(crate_dir, PREFIX).unwrap();
    let abi_file = get_abi_file(&abi).unwrap();
    if is_update() {
        write_files(crate_dir, &[abi_file]).unwrap();
    } else {
        let changed = find_changed_files(crate_dir, &[abi_file]);
        assert_none_is_stale(crate_dir, &changed);
    }

    for (language, folder) in WRAPPERS {
        let files = generate(&abi, language).unwrap();
        check_layer(&get_layer_dir(folder), &files);
    }
}

fn is_update() -> bool {
    env::var_os(UPDATE_VARIABLE).is_some()
}

fn get_layer_dir(folder: &str) -> PathBuf {
    let bindings_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../bindings");
    bindings_dir.join(folder).join("generated/qrace_cloud")
}

/// Fails if a file of the layer is not as generated, or was generated once and is no more.
fn check_layer(folder: &Path, files: &[GeneratedFile]) {
    if is_update() {
        write_files(folder, files).unwrap();
        remove_leftover_files(folder, files).unwrap();
        return;
    }
    let mut stale = find_changed_files(folder, files);
    stale.extend(find_leftover_files(folder, files).unwrap());
    assert_none_is_stale(folder, &stale);
}

fn assert_none_is_stale(folder: &Path, stale: &[String]) {
    assert!(
        stale.is_empty(),
        "{} is out of date in {}; run `{UPDATE_COMMAND}`",
        stale.join(", "),
        folder.display()
    );
}
