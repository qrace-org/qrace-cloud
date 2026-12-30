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

/// Names the macOS shared library so that it is found through the caller's run path, wherever Cargo built
/// it: rustc would name it by the folder it was linked in. A package that gives the file another name says
/// which in `QRACE_LIBRARY_NAME`.
fn main() {
    println!("cargo:rerun-if-env-changed=QRACE_LIBRARY_NAME");
    let given = std::env::var("QRACE_LIBRARY_NAME");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let name = given.unwrap_or("libqrace_cloud_ffi.dylib".into());
        println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/{name}");
    }
}
