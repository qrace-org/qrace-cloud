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

//! The description of the API that others build on.

use qrace_cloud::write_openapi;

use crate::utils::cloud::TestCloud;

const KEPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/openapi/openapi.json");

/// Write it anew with `QRACE_UPDATE_OPENAPI=1`.
#[test]
fn the_description_that_is_kept_is_that_of_the_api() {
    let written = write_openapi() + "\n";
    if std::env::var_os("QRACE_UPDATE_OPENAPI").is_some() {
        std::fs::write(KEPT, &written).unwrap();
    }

    assert_eq!(std::fs::read_to_string(KEPT).unwrap(), written);
}

#[tokio::test]
async fn a_cloud_describes_itself() {
    let cloud = TestCloud::start("").await;

    let answer = cloud.get("/api/v1/openapi.json").await;

    let served: serde_json::Value = serde_json::from_str(&answer.body).unwrap();
    let written: serde_json::Value = serde_json::from_str(&write_openapi()).unwrap();
    assert_eq!(served, written);
}
