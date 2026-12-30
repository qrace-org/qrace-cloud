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
//! A program and a cloud.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::process::Command;
use std::thread;

use qrace_cloud::{Cloud, Config, TokenScope, create_token};
use qrace_cloud_client::{Client, ClientError, ErrorKind};
use qrace_cloud_test_db::TestDatabase;
use serde_json::{Value, json};
use tempfile::TempDir;

/// A cloud that is served for as long as this is there, and a token of its administrator.
struct Lab {
    url: String,
    token: String,
    _database: TestDatabase,
    _folder: TempDir,
}

impl Lab {
    async fn start() -> Self {
        let database = TestDatabase::create().await;
        let folder = tempfile::tempdir().unwrap();
        // A port that was free a moment ago.
        let address = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let url = format!("http://{address}");
        let config = Config::parse(&format!(
            "database.url = \"{}\"\naccounts.admins = [\"root@example.com\"]\n\
             server = {{ url = \"{url}\", address = \"{address}\", folder = \"{}\" }}",
            database.url,
            folder.path().display()
        ))
        .unwrap();
        let token = create_token(&config, "root@example.com", TokenScope::Everything, 1)
            .await
            .unwrap();
        let cloud = Cloud::start(config).await.unwrap();
        tokio::spawn(cloud.serve(std::future::pending()));
        while tokio::net::TcpStream::connect(address).await.is_err() {
            tokio::task::yield_now().await;
        }
        Self {
            url,
            token,
            _database: database,
            _folder: folder,
        }
    }

    /// Asks the cloud off the threads that serve it.
    async fn ask<T: Send + 'static>(&self, ask: impl FnOnce(Client) -> T + Send + 'static) -> T {
        let client = Client::connect(&self.url, Some(&self.token)).unwrap();
        tokio::task::spawn_blocking(move || ask(client))
            .await
            .unwrap()
    }
}

/// Answers one request with this text, and gives what was asked once it is.
fn answer_once(answer: String) -> (SocketAddr, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let asked = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buffer = [0; 4096];
        let length = stream.read(&mut buffer).unwrap();
        stream.write_all(answer.as_bytes()).unwrap();
        String::from_utf8_lossy(&buffer[..length]).into_owned()
    });
    (address, asked)
}

fn kind_of<T: std::fmt::Debug>(result: Result<T, ClientError>) -> ErrorKind {
    result.unwrap_err().kind
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_uses_a_cloud_as_a_person_does() {
    let lab = Lab::start().await;

    let (made, changed, listed, deleted, gone) = lab
        .ask(|client| {
            let new =
                json!({"name": "Notes / 1", "owner_email": "root@example.com", "qpu_seconds": 5});
            let made = client.call("create_project", &new).unwrap();
            let change = json!({"id": made["id"], "description": "On the engine"});
            let changed = client.call("change_project", &change).unwrap();
            let listed = client.call("list_projects", &json!({"all": true, "limit": 1}));
            let id = json!({"id": made["id"]});
            let deleted = client.call("delete_project", &id).unwrap();
            (
                made,
                changed,
                listed.unwrap(),
                deleted,
                client.call("get_project", &id),
            )
        })
        .await;

    assert_eq!(made["qpu_seconds"], 5.0);
    assert_eq!(changed["description"], "On the engine");
    assert_eq!(listed["data"].as_array().unwrap().len(), 1);
    assert_eq!(deleted, Value::Null);
    let gone = gone.unwrap_err();
    assert_eq!(gone.kind, ErrorKind::NotFound);
    assert!(gone.message.contains("project"), "{gone}");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_makes_no_sense_is_not_even_sent() {
    let client = Client::connect("http://127.0.0.1:9", None).unwrap();

    for (operation, arguments, reason) in [
        ("get_devcie", json!({}), "no operation"),
        ("get_device", json!({"nam": "loke"}), "it takes name"),
        ("get_device", json!({}), "needs a name"),
        ("get_device", json!({"name": ".."}), "needs a name"),
        ("get_device", json!({"name": ".\t."}), "control character"),
        ("get_device", json!({"name": "lo\nke"}), "control character"),
        ("get_device", json!({"name": ["loke"]}), "one text"),
        ("get_device", json!("loke"), "no object"),
        ("get_data", json!({"id": "1"}), "download it"),
    ] {
        let error = client.call(operation, &arguments).unwrap_err();
        assert_eq!(error.kind, ErrorKind::InvalidInput);
        assert!(error.message.contains(reason), "{error}");
    }
    let unreachable = client.call("list_devices", &Value::Null);
    assert_eq!(kind_of(unreachable), ErrorKind::Unavailable);
}

#[test]
fn a_token_goes_nowhere_that_others_can_read_it() {
    for url in [
        "http://cloud.example.com",
        "http://127.0.0.1.example.com",
        "ftp://127.0.0.1",
        "cloud.example.com",
    ] {
        let refused = Client::connect(url, Some("a-token"));
        assert_eq!(kind_of(refused), ErrorKind::InvalidInput, "{url}");
    }
    let (elsewhere, _) = answer_once(String::new());
    let (address, _) = answer_once(format!(
        "HTTP/1.1 302 Found\r\nlocation: http://{elsewhere}/\r\ncontent-length: 0\r\n\r\n"
    ));
    let client = Client::connect(&format!("http://{address}"), Some("a-token")).unwrap();

    let error = client.call("get_me", &Value::Null).unwrap_err();

    assert!(error.message.contains("302"), "{error}");
    assert!(!format!("{client:?}").contains("a-token"));
}

/// Runs this program again for the test after it alone, as the environment of a program is for all of its threads.
#[test]
fn a_token_goes_to_no_proxy_without_https() {
    let (proxy, _) = answer_once("HTTP/1.1 418 A proxy\r\ncontent-length: 0\r\n\r\n".to_owned());

    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "asks_beside_a_proxy", "--ignored"])
        .env("ALL_PROXY", format!("http://{proxy}"))
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .output()
        .unwrap();

    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(printed.contains("1 passed"), "{printed}");
}

#[test]
#[ignore = "a_token_goes_to_no_proxy_without_https runs it"]
fn asks_beside_a_proxy() {
    let client = Client::connect("http://127.0.0.1:9", Some("a-token")).unwrap();

    let error = client.call("get_me", &Value::Null).unwrap_err();

    assert!(error.message.contains("cannot be reached"), "{error}");
}

#[test]
fn an_argument_stays_in_its_place_in_the_address() {
    let (address, asked) = answer_once(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\n\r\n{}"
            .to_owned(),
    );
    let client = Client::connect(&format!("http://{address}/lab/"), Some("a-token")).unwrap();

    let arguments = json!({"name": "a/../b?c", "since": "1 & 2", "mine": true, "limit": null});
    client.call("list_bookings", &arguments).unwrap();

    let asked = asked.join().unwrap();
    assert!(
        asked.starts_with(
            "GET /lab/api/v1/devices/a%2F..%2Fb%3Fc/bookings?since=1+%26+2&mine=true HTTP/1.1"
        ),
        "{asked}"
    );
    assert!(asked.contains("authorization: Bearer a-token"), "{asked}");
}

#[test]
fn a_file_is_there_once_it_is_whole() {
    let folder = tempfile::tempdir().unwrap();
    let download = |answer: &str| {
        let (address, _) = answer_once(answer.to_owned());
        let client = Client::connect(&format!("http://{address}"), None).unwrap();
        let file = folder.path().join("job.npz");
        client.download("get_data", &json!({"id": "1"}), &file)
    };
    let list_files = || std::fs::read_dir(folder.path()).unwrap().count();
    let head =
        "HTTP/1.1 200 OK\r\ncontent-type: application/octet-stream\r\ncontent-length: 9\r\n\r\n";

    let broken = download(&format!("{head}all"));
    let count_broken = list_files();
    let refused =
        download("HTTP/1.1 409 Conflict\r\ncontent-length: 21\r\n\r\n{\"detail\": \"not yet\"}");
    download(&format!("{head}all of it")).unwrap();

    assert_eq!(kind_of(broken), ErrorKind::Io);
    assert_eq!(count_broken, 0);
    assert_eq!(refused.unwrap_err().message, "not yet");
    assert_eq!(
        std::fs::read(folder.path().join("job.npz")).unwrap(),
        b"all of it"
    );
    assert_eq!(list_files(), 1);
}
