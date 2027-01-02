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

//! The files of projects.

use std::net::SocketAddr;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::utils::browser::{Browser, ORIGIN};
use crate::utils::cloud::Answer;

/// The files of a project, as a member has them in a browser.
pub struct Folder<'a> {
    browser: &'a Browser<'a>,
    pub path: String,
}

impl<'a> Folder<'a> {
    /// Those of the project that someone has to themselves.
    pub async fn open(browser: &'a Browser<'a>) -> Self {
        let projects = browser.get("/api/v1/projects").await.json();
        let id = projects["data"][0]["id"].as_str().unwrap();
        Self::open_of(browser, id)
    }

    pub fn open_of(browser: &'a Browser<'a>, project_id: &str) -> Self {
        let path = format!("/api/v1/projects/{project_id}/files");
        Self { browser, path }
    }

    pub async fn ask(&self, method: Method, rest: &str, body: Value) -> Answer {
        let path = format!("{}{rest}", self.path);
        self.browser.change(method, &path, &body).await
    }

    pub async fn add(&self, path: &str, content: &str) -> Answer {
        let new = json!({"path": path, "content": content});
        self.ask(Method::POST, "", new).await
    }

    /// Adds a file, and gives the part of its address after that of the folder.
    pub async fn add_file(&self, path: &str, content: &str) -> String {
        let answer = self.add(path, content).await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        format!("/{}", answer.json()["id"].as_str().unwrap())
    }

    pub async fn read(&self, file: &str) -> Value {
        self.browser
            .get(&format!("{}{file}", self.path))
            .await
            .json()
    }

    /// Asks for the bundle of the files, or sends one.
    pub async fn ask_for_bundle(&self, address: SocketAddr, bundle: Option<Vec<u8>>) -> Vec<u8> {
        let url = format!("http://{address}{}/bundle", self.path);
        let client = reqwest::Client::new();
        let request = match bundle {
            Some(bundle) => client.post(url).body(bundle),
            None => client.get(url),
        };
        let request = request
            .header("cookie", &self.browser.cookie)
            .header("origin", ORIGIN);
        let answer = request.send().await.unwrap();
        answer.bytes().await.unwrap().to_vec()
    }

    pub async fn list_paths(&self) -> Vec<String> {
        let list = self.read("").await;
        let files = list["files"].as_array().unwrap().iter();
        files
            .map(|file| file["path"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// A change by an open page to a revision of a file.
pub fn write_change(client_id: &str, revision: i64, change: &Value) -> Value {
    json!({"client_id": client_id, "revision": revision, "changes": [change]})
}
