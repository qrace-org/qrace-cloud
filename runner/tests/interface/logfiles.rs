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

//! The download of a job's results file

use serde_json::json;

use crate::utils::runner::*;

/// The header that carries the job's token
fn bearer(token: &str) -> [(String, String); 1] {
    [("authorization".to_owned(), format!("Bearer {token}"))]
}

/// A job of a user with its results in the pool, and the job's token
async fn with_results(api: &TestApi) -> (String, String) {
    api.publish().await;
    let user = api.new_user().await;
    let job_id = uuid4();
    let token = api.token(&user, &job_id).await;
    let response = api.upload(&token, &job_file(&job_id), "").await;
    assert_eq!(response.status, 200);
    let pool = api.devices.default_device().log_file_pool();
    std::fs::write(pool.join(format!("{job_id}.npz")), "0123456789").unwrap();
    (job_id, token)
}

#[tokio::test]
async fn download_logfile() {
    let api = TestApi::start().await;
    let (job_id, token) = with_results(&api).await;
    let path = format!("/logfiles/{job_id}");

    let response = api.send("GET", &path, &bearer(&token), "").await;

    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"0123456789");
    assert_eq!(response.header("content-type"), "application/octet-stream");
    assert_eq!(response.header("accept-ranges"), "bytes");
    assert_eq!(response.header("content-length"), "10");

    let mut headers = bearer(&token).to_vec();
    headers.push(("range".to_owned(), "bytes=2-4".to_owned()));
    let part = api.send("GET", &path, &headers, "").await;
    assert_eq!(part.status, 206);
    assert_eq!(part.body, b"234");
    assert_eq!(part.header("content-range"), "bytes 2-4/10");

    headers[1].1 = "bytes=0-1,5-6".to_owned();
    let parts = api.send("GET", &path, &headers, "").await;
    assert_eq!(parts.status, 206);
    assert_eq!(parts.header("content-length"), parts.body.len().to_string());

    headers[1].1 = "bytes=20-".to_owned();
    let beyond = api.send("GET", &path, &headers, "").await;
    assert_eq!(beyond.status, 416);
    assert_eq!(beyond.header("content-range"), "bytes */10");
}

#[tokio::test]
async fn logfile_for_non_existing_job() {
    let api = TestApi::start().await;
    let user = api.new_user().await;
    let job_id = uuid4();
    let token = api.token(&user, &job_id).await;

    let response = api
        .send("GET", &format!("/logfiles/{job_id}"), &bearer(&token), "")
        .await;

    let expected = json!({"detail": format!("job {job_id} does not exist")});
    assert_eq!(response.both(), (404, expected));
}

#[tokio::test]
async fn unauthenticated_download_logfile() {
    let api = TestApi::start().await;
    let (job_id, _) = with_results(&api).await;
    let path = format!("/logfiles/{job_id}");

    let anonymous = api.anonymous("GET", &path).await;
    let wrong = api.send("GET", &path, &bearer("foo"), "").await;

    let expected = json!({"detail": "user not authenticated"});
    assert_eq!(anonymous.both(), (401, expected));
    assert_eq!(wrong.both(), (401, json!({"detail": "not authenticated"})));
}
