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
//! Starts a cloud on this machine, and shares time on its devices as an administrator.
//!
//!     cargo run --example share_time <folder for its files> <port>

use std::error::Error;

use qrace_cloud::blocking::{CloudServer, create_token};
use qrace_cloud::{Config, TokenScope};
use qrace_cloud_client::{Client, ErrorKind};
use serde_json::json;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [folder, port] = arguments.as_slice() else {
        return Err("usage: share_time <folder> <port>".into());
    };
    let config = Config::parse(&format!(
        r#"
        server = {{ url = "http://127.0.0.1:{port}", address = "127.0.0.1:{port}", folder = "{folder}/files" }}
        database.url = "sqlite://{folder}/cloud.db"
        accounts.admins = ["ada@example.com"]
        "#
    ))?;
    let server = CloudServer::start(config.clone())?;

    // She does all that she may from here, as if she had signed in.
    let token = create_token(&config, "ada@example.com", TokenScope::Everything, 1)?;
    let client = Client::connect(server.url(), Some(&token))?;
    let project = client.call(
        "create_project",
        &json!({"name": "Bell pairs", "owner_email": "ada@example.com", "qpu_seconds": 60}),
    )?;
    println!("{} has {} seconds", project["name"], project["qpu_seconds"]);

    match client.call("get_project", &json!({"id": "none"})) {
        Err(error) if error.kind == ErrorKind::NotFound => println!("refused: {error}"),
        other => return Err(format!("a project that is not there gave {other:?}").into()),
    }
    Ok(())
}
