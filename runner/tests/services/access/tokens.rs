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

//! The jobs' tokens against those the Python backend issued, recorded in
//! tests/fixtures/reference/cloud

use qrace_runner::services::access::tokens::{self, Claims};
use serde_json::Value;

const SECRET: &str = "a secret of thirty-two bytes or more, as HS256 wants";

/// What the Python backend made
fn python(name: &str) -> String {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/reference/cloud/vectors.json");
    let vectors: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    vectors[name].as_str().unwrap().to_owned()
}

#[test]
fn tokens_are_issued_and_read() {
    let claims = Claims {
        job_id: "a job é".to_owned(),
        user_id: "a user".to_owned(),
        is_pulse_allowed: true,
        project_id: Some("a project".to_owned()),
    };

    let ours = tokens::encode(&claims, SECRET, 100.0);

    assert_eq!(tokens::decode(&ours, SECRET).unwrap(), claims);
    assert_eq!(
        tokens::decode(&python("token"), SECRET).unwrap(),
        Claims {
            is_pulse_allowed: false,
            project_id: None,
            ..claims
        }
    );
}
