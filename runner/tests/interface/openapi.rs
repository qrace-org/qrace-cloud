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

//! The schema served is the committed one, events and all

use serde_json::{Value, json};

use crate::utils::runner::*;

const COMMITTED: &str = include_str!("../../openapi/openapi.json");

#[tokio::test]
async fn the_committed_schema_is_served_unchanged() {
    let api = TestApi::start().await;

    let response = api.anonymous("GET", "/openapi.json").await;
    let prefixed = api.anonymous("GET", "/system_test/openapi.json").await;

    let mut committed: Value = serde_json::from_str(COMMITTED).unwrap();
    assert_eq!(response.json(), committed);
    committed["servers"] = json!([{"url": "/system_test"}]);
    assert_eq!(prefixed.json(), committed);
}

#[tokio::test]
async fn documentation_pages_load_the_schema_under_the_device_prefix() {
    let api = TestApi::start().await;
    for path in ["/docs", "/redoc"] {
        let page = api.anonymous("GET", &format!("/system_test{path}")).await;

        let text = String::from_utf8(page.body).unwrap();
        assert!(text.contains("/system_test/openapi.json"), "{path}");
    }
    let redirect = api.anonymous("GET", "/docs/oauth2-redirect").await;
    assert_eq!(redirect.status, 200);
}
