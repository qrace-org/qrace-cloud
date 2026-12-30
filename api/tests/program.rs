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

//! The program, as someone types its commands.

use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Output};
use std::time::Duration;

use qrace_cloud::services::devices::CloudKey;
use reqwest::header::{COOKIE, LOCATION, SET_COOKIE};
use reqwest::redirect::Policy;
use reqwest::{Client, Response, StatusCode};

const PROGRAM: &str = env!("CARGO_BIN_EXE_qrace-cloud");

/// A program that is stopped when the test ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

/// Writes the configuration of a cloud into a folder.
fn configure(folder: &Path, server: &str) {
    let folder_name = folder.display();
    let text = format!(
        "[server]\nfolder = \"{folder_name}\"\n{server}\n[database]\nurl = \"sqlite://{folder_name}/cloud.db\""
    );
    fs::write(folder.join("cloud.toml"), text).unwrap();
}

fn sign_in(folder: &Path) -> Output {
    let mut command = Command::new(PROGRAM);
    command.args(["sign-in", "ada@example.com"]);
    command.current_dir(folder).output().unwrap()
}

fn new_chip(folder: &Path, name: &str) -> Output {
    let mut command = Command::new(PROGRAM);
    command.args(["new-chip", name]);
    command.current_dir(folder).output().unwrap()
}

/// Goes to an address, once there is a cloud, and follows no redirect.
async fn visit(address: &str, cookie: &str) -> Response {
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    for _ in 0..1000 {
        if let Ok(answer) = client.get(address).header(COOKIE, cookie).send().await {
            return answer;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("there is no cloud");
}

#[test]
fn every_command_has_a_page_of_the_manual_with_an_example() {
    let folder = tempfile::tempdir().unwrap();

    let written = Command::new(PROGRAM)
        .arg("manual")
        .arg(folder.path())
        .status()
        .unwrap();

    assert!(written.success());
    for command in [
        "start",
        "token",
        "sign-in",
        "new-chip",
        "openapi",
        "completions",
    ] {
        let page = folder.path().join(format!("qrace-cloud-{command}.1"));
        let text = fs::read_to_string(page).unwrap();
        assert!(text.contains("Example:"), "{command} has no example");
    }
}

#[test]
fn a_shell_can_complete_the_commands() {
    let printed = Command::new(PROGRAM)
        .args(["completions", "bash"])
        .output()
        .unwrap();

    let script = String::from_utf8(printed.stdout).unwrap();
    assert!(script.contains("qrace-cloud") && script.contains("token"));
}

#[tokio::test]
async fn an_operator_signs_a_browser_in_once() {
    let folder = tempfile::tempdir().unwrap();
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = free.local_addr().unwrap();
    drop(free);
    let server = format!("address = \"{address}\"\nurl = \"http://{address}\"");
    configure(folder.path(), &server);
    let mut start = Command::new(PROGRAM);
    start.arg("start").current_dir(folder.path());
    let _cloud = Running(start.spawn().unwrap());
    let health = visit(&format!("http://{address}/api/v1/health"), "").await;
    assert_eq!(health.status(), StatusCode::OK);

    let printed = String::from_utf8(sign_in(folder.path()).stdout).unwrap();
    let first = visit(printed.trim(), "").await;
    let second = visit(printed.trim(), "").await;

    assert_eq!(first.status(), StatusCode::SEE_OTHER);
    assert_eq!(first.headers()[LOCATION], "/");
    assert_eq!(second.status(), StatusCode::FORBIDDEN);
    assert!(second.headers().get(SET_COOKIE).is_none());
    let cookie = first.headers()[SET_COOKIE].to_str().unwrap();
    let me = visit(&format!("http://{address}/api/v1/me"), cookie).await;
    assert!(me.text().await.unwrap().contains("ada@example.com"));
}

#[test]
fn nobody_is_signed_in_so_on_a_cloud_that_others_reach() {
    let folder = tempfile::tempdir().unwrap();
    configure(folder.path(), "url = \"https://cloud.example.com\"");

    let refused = sign_in(folder.path());

    assert!(!refused.status.success() && refused.stdout.is_empty());
    let reason = String::from_utf8(refused.stderr).unwrap();
    assert!(reason.contains("only its own machine reaches"), "{reason}");
}

#[test]
fn an_operator_gets_the_command_that_registers_a_runner() {
    let folder = tempfile::tempdir().unwrap();
    configure(folder.path(), "url = \"https://cloud.example.com\"");
    let too_early = String::from_utf8(new_chip(folder.path(), "loke").stderr).unwrap();
    CloudKey::read_or_make(&folder.path().join("private-key.pem")).unwrap();
    let printed = String::from_utf8(new_chip(folder.path(), "loke").stdout).unwrap();
    let refused = String::from_utf8(new_chip(folder.path(), "lo/ke").stderr).unwrap();

    let start =
        "sudo qrace-runner register --url https://cloud.example.com --token qrace_reg_loke.";
    assert!(printed.starts_with(start), "{printed}");
    assert!(printed.contains(" --fingerprint "), "{printed}");
    assert!(refused.contains("a name has up to 64"), "{refused}");
    assert!(too_early.contains("as it first starts"), "{too_early}");
}
