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

//! What a cloud does with every request, whatever it asks for.

use axum::body::Body;
use axum::http::{Request, StatusCode};

use crate::utils::cloud::TestCloud;

#[tokio::test]
async fn a_cloud_says_that_it_runs() {
    let cloud = TestCloud::start("").await;

    let answer = cloud.get("/api/v1/health").await;

    assert_eq!(answer.status, StatusCode::OK);
    assert!(answer.body.contains("\"status\":\"ok\""), "{}", answer.body);
}

#[tokio::test]
async fn an_unknown_path_is_an_error_like_every_other() {
    let cloud = TestCloud::start("").await;

    for path in ["/nothing", "/api/v1/nothing"] {
        let answer = cloud.get(path).await;

        assert_eq!(answer.status, StatusCode::NOT_FOUND);
        assert_eq!(answer.body, "{\"detail\":\"there is no such path\"}");
    }
}

#[tokio::test]
async fn one_who_asks_too_often_is_told_how_long_to_wait() {
    let cloud = TestCloud::start("limits.requests_per_minute = 2").await;
    cloud.get("/api/v1/health").await;
    cloud.get("/api/v1/health").await;

    let answer = cloud.get("/api/v1/health").await;

    assert_eq!(answer.status, StatusCode::TOO_MANY_REQUESTS);
    let wait: u64 = answer.headers["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=61).contains(&wait), "{wait}");
}

#[tokio::test]
async fn a_body_that_is_too_large_is_refused() {
    let cloud = TestCloud::start("limits.max_body_bytes = 10").await;

    let answer = cloud
        .send(
            Request::post("/api/v1/health")
                .body(Body::from("a".repeat(11)))
                .unwrap(),
        )
        .await;

    assert!(answer.status.is_client_error(), "{}", answer.status);
}

#[tokio::test]
async fn pages_are_served_beside_the_api() {
    let cloud = TestCloud::start("server.pages = \"{folder}/pages\"").await;
    cloud.write("pages/index.html", "the pages");
    cloud.write("pages/style.css", "the style");

    let style = cloud.get("/style.css").await;
    let own_way = cloud.get("/devices/loke").await;
    let api = cloud.get("/api/v1/nothing").await;

    assert_eq!(style.body, "the style");
    assert_eq!(
        (own_way.status, own_way.body.as_str()),
        (StatusCode::OK, "the pages")
    );
    assert_eq!(api.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_file_outside_the_pages_is_not_served() {
    let cloud = TestCloud::start("server.pages = \"{folder}/pages\"").await;
    cloud.write("pages/index.html", "the pages");

    for path in ["/../cloud.db", "/%2e%2e/cloud.db", "/..%2fcloud.db"] {
        let answer = cloud.get(path).await;

        assert!(!answer.body.contains("SQLite"), "{path}");
    }
}

#[tokio::test]
async fn a_browser_is_told_to_be_careful_with_every_answer() {
    let cloud = TestCloud::start("").await;

    for path in ["/api/v1/health", "/nothing"] {
        let headers = cloud.get(path).await.headers;

        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert_eq!(headers["x-frame-options"], "DENY");
    }
}
