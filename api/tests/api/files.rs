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

use std::io::{Cursor, Read};
use std::net::SocketAddr;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use futures_util::StreamExt;
use serde_json::{Value, json};
use zip::ZipArchive;

use crate::utils::browser::{Browser, ORIGIN, SharedCloud, read_change, watch};
use crate::utils::cloud::Answer;
use crate::utils::git::{import_commits, run_git};

const BELL: &str = "OPENQASM 3.0;\nqubit[2] q;\n";

/// The files of the project that someone has to themselves.
struct Folder<'a> {
    browser: &'a Browser<'a>,
    path: String,
}

impl<'a> Folder<'a> {
    async fn open(browser: &'a Browser<'a>) -> Self {
        let projects = browser.get("/api/v1/projects").await.json();
        let id = projects["data"][0]["id"].as_str().unwrap();
        Self::open_of(browser, id)
    }

    fn open_of(browser: &'a Browser<'a>, project_id: &str) -> Self {
        let path = format!("/api/v1/projects/{project_id}/files");
        Self { browser, path }
    }

    async fn ask(&self, method: Method, rest: &str, body: Value) -> Answer {
        let path = format!("{}{rest}", self.path);
        self.browser.change(method, &path, &body).await
    }

    async fn add(&self, path: &str, content: &str) -> Answer {
        let new = json!({"path": path, "content": content});
        self.ask(Method::POST, "", new).await
    }

    /// Adds a file, and gives the part of its address after that of the folder.
    async fn add_file(&self, path: &str, content: &str) -> String {
        let answer = self.add(path, content).await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        format!("/{}", answer.json()["id"].as_str().unwrap())
    }

    async fn read(&self, file: &str) -> Value {
        self.browser
            .get(&format!("{}{file}", self.path))
            .await
            .json()
    }

    /// Asks for the bundle of the files, or sends one.
    async fn ask_for_bundle(&self, address: SocketAddr, bundle: Option<Vec<u8>>) -> Vec<u8> {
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

    async fn list_paths(&self) -> Vec<String> {
        let list = self.read("").await;
        let files = list["files"].as_array().unwrap().iter();
        files
            .map(|file| file["path"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// A change by an open page to a revision of a file.
fn write_change(client_id: &str, revision: i64, change: &Value) -> Value {
    json!({"client_id": client_id, "revision": revision, "changes": [change]})
}

#[tokio::test]
async fn a_file_is_kept_renamed_and_deleted() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let bell = folder.add_file("bell.qasm", BELL).await;

    let taken = folder.add("bell.qasm", "").await;
    let no_circuit = folder.add("bell.py", "").await;
    let path = json!({"path": "pairs/bell.qasm"});
    let renamed = folder.ask(Method::PATCH, &bell, path).await;

    assert_eq!(taken.status, StatusCode::CONFLICT, "{}", taken.body);
    assert_eq!(no_circuit.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(renamed.json()["path"], "pairs/bell.qasm");
    let file = folder.read(&bell).await;
    assert_eq!(file["content"], BELL);
    assert_eq!(folder.read("").await["used_bytes"], BELL.len());
    let deleted = folder.ask(Method::DELETE, &bell, json!({})).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert!(folder.list_paths().await.is_empty());
}

#[tokio::test]
async fn a_folder_is_renamed_and_deleted_with_what_is_in_it() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    for path in ["a/b/one.qasm", "a/two.qasm", "ab/three.qasm", "c/two.qasm"] {
        folder.add_file(path, "").await;
    }

    let taken = json!({"folder": "a", "path": "c"});
    let inside = json!({"folder": "a", "path": "a/b"});
    for body in [taken, inside] {
        let refused = folder.ask(Method::PATCH, "", body).await;
        assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
    }
    let renamed = json!({"folder": "a", "path": "d/e"});
    let renamed = folder.ask(Method::PATCH, "", renamed).await;

    assert_eq!(renamed.status, StatusCode::NO_CONTENT, "{}", renamed.body);
    let paths = folder.list_paths().await;
    let expected = [
        "ab/three.qasm",
        "c/two.qasm",
        "d/e/b/one.qasm",
        "d/e/two.qasm",
    ];
    assert_eq!(paths, expected);
    folder.ask(Method::DELETE, "?folder=d", json!({})).await;
    assert_eq!(folder.list_paths().await, ["ab/three.qasm", "c/two.qasm"]);
    let missing = folder.ask(Method::DELETE, "?folder=d", json!({})).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn two_who_write_at_once_come_to_the_same_text() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let new = json!({"name": "Qubits", "owner_email": "ada@example.com"});
    let project = root.change(Method::POST, "/api/v1/projects", &new).await;
    let id = project.json()["id"].as_str().unwrap().to_owned();
    let of_ada = Folder::open_of(&ada, &id);
    let of_eve = Folder::open_of(&eve, &id);
    let bell = of_ada.add_file("bell.qasm", "h q;").await;
    let changes = format!("{bell}/changes");
    let hers = write_change("eve's page", 0, &json!([4, [0, "", "y q;"]]));

    let stranger = of_eve.ask(Method::POST, &changes, hers.clone()).await;
    assert_eq!(stranger.status, StatusCode::NOT_FOUND);
    let email = json!({"email": "eve@example.com"});
    let members = format!("/api/v1/projects/{id}/members");
    ada.change(Method::POST, &members, &email).await;
    let own = write_change("ada's page", 0, &json!([[1, "x"], 3]));
    of_ada.ask(Method::POST, &changes, own).await;

    let late = of_eve.ask(Method::POST, &changes, hers).await;
    assert_eq!(late.status, StatusCode::CONFLICT, "{}", late.body);
    let missed = of_eve.read(&format!("{changes}?since=0")).await;
    let expected = json!([{"client_id": "ada's page", "change": [[1, "x"], 3]}]);
    assert_eq!(missed, expected);
    let hers = write_change("eve's page", 1, &json!([4, [0, "", "y q;"]]));
    let saved = of_eve.ask(Method::POST, &changes, hers).await;
    assert_eq!(saved.json()["revision"], 2, "{}", saved.body);
    assert_eq!(of_ada.read(&bell).await["content"], "x q;\ny q;");
}

#[tokio::test]
async fn a_file_of_the_most_bytes_is_sent_though_its_json_has_more() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let lines = "\n".repeat(1 << 20);

    let bell = folder.add_file("bell.qasm", &lines).await;
    let content = json!({"content": format!("{lines}x")});
    let refused = folder
        .ask(Method::PUT, &format!("{bell}/content"), content)
        .await;

    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.body.contains("at most 1 MiB"), "{}", refused.body);
}

#[tokio::test]
async fn a_folder_goes_up_to_where_another_of_its_name_was() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    folder.add_file("x/a/a/f.qasm", BELL).await;
    folder.add_file("x/a/f.qasm", BELL).await;

    let up = json!({"folder": "x/a", "path": "x"});
    let answer = folder.ask(Method::PATCH, "", up).await;

    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.body);
    assert_eq!(folder.list_paths().await, ["x/a/f.qasm", "x/f.qasm"]);
}

#[tokio::test]
async fn a_page_is_told_up_to_where_its_changes_were_taken() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let bell = folder.add_file("bell.qasm", "h q;").await;
    for (page, revision) in [("one", 0), ("one", 1), ("two", 2)] {
        let length = 4 + revision;
        let body = write_change(page, revision, &json!([length, [0, "x"]]));
        folder
            .ask(Method::POST, &format!("{bell}/changes"), body)
            .await;
    }

    let one = folder.read(&format!("{bell}?client_id=one")).await;
    let other = folder.read(&format!("{bell}?client_id=three")).await;

    assert_eq!(
        (&one["client_revision"], &one["revision"]),
        (&json!(2), &json!(3))
    );
    assert_eq!(other["client_revision"], Value::Null);
}

#[tokio::test]
async fn a_change_that_does_not_fit_changes_nothing() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let bell = folder.add_file("bell.qasm", "h q;").await;
    let changes = format!("{bell}/changes");

    for change in [json!([3]), json!([4, [0, "\u{0}"]]), json!([4, [0, "\r"]])] {
        let body = write_change("page", 0, &change);
        let refused = folder.ask(Method::POST, &changes, body).await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{change}");
    }
    let file = folder.read(&bell).await;
    assert_eq!(
        (&file["content"], &file["revision"]),
        (&json!("h q;"), &json!(0))
    );
}

#[tokio::test]
async fn a_program_puts_other_content_in_a_file() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let bell = folder.add_file("bell.qasm", "h q;").await;
    let content = json!({"content": "h q;\r\nx q;\r\n"});

    folder
        .ask(Method::PUT, &format!("{bell}/content"), content)
        .await;

    assert_eq!(folder.read(&bell).await["content"], "h q;\nx q;\n");
    let changes = folder.read(&format!("{bell}/changes?since=0")).await;
    assert_eq!(changes[0]["change"], json!([4, [0, "", "x q;", ""]]));
}

#[tokio::test]
async fn a_project_has_no_more_bytes_than_it_may() {
    let limit = "limits.max_project_file_bytes = 10\n";
    let shared = SharedCloud::start_with(limit).await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let one = folder.add_file("one.qasm", "h q;x q;").await;
    let changes = format!("{one}/changes");

    let too_large = folder.add("two.qasm", "x q;").await;
    let too_long = write_change("page", 0, &json!([8, [0, "901"]]));
    let too_long = folder.ask(Method::POST, &changes, too_long).await;
    let fitting = write_change("page", 0, &json!([8, [0, "90"]]));
    let fitting = folder.ask(Method::POST, &changes, fitting).await;

    assert_eq!(too_large.status, StatusCode::CONFLICT);
    assert_eq!(too_long.status, StatusCode::CONFLICT);
    assert_eq!(fitting.status, StatusCode::OK, "{}", fitting.body);
    let list = folder.read("").await;
    assert_eq!(
        (&list["used_bytes"], &list["max_bytes"]),
        (&json!(10), &json!(10))
    );
}

#[tokio::test]
async fn what_is_no_circuit_makes_no_file() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;

    let refused = folder
        .add("bell.qasm", "qubit q;\nimport numpy as np\n")
        .await;

    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json()["line"], 2, "{}", refused.body);
    assert!(folder.list_paths().await.is_empty());
}

#[tokio::test]
async fn a_folder_comes_as_an_archive() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    folder.add_file("a/b/bell.qasm", BELL).await;
    folder.add_file("other.qasm", "").await;
    let address = shared.cloud.serve().await;
    let get = async |rest: &str| {
        let url = format!("http://{address}{}/archive{rest}", folder.path);
        let asked = reqwest::Client::new()
            .get(url)
            .header("cookie", &ada.cookie);
        let bytes = asked.send().await.unwrap().bytes().await.unwrap();
        ZipArchive::new(Cursor::new(bytes)).unwrap()
    };

    let mut part = get("?folder=a/b").await;
    let all = get("").await;

    let mut content = String::new();
    let mut bell = part.by_name("b/bell.qasm").unwrap();
    bell.read_to_string(&mut content).unwrap();
    assert_eq!(content, BELL);
    drop(bell);
    assert_eq!((part.len(), all.len()), (1, 2));
}

#[tokio::test]
async fn the_history_goes_to_git_and_comes_back() {
    let shared = SharedCloud::start().await;
    let (ada, grace) = (shared.sign_in("ada").await, shared.sign_in("grace").await);
    let (folder, other) = (Folder::open(&ada).await, Folder::open(&grace).await);
    let address = shared.cloud.serve().await;
    let computer = tempfile::tempdir().unwrap();
    let git = |arguments: &[&str]| run_git(computer.path(), arguments);
    // So long that git keeps a version as its difference from the next.
    let (long, longer) = ("x q[0];\n".repeat(200), "x q[0];\n".repeat(201));
    let bell = folder.add_file("pairs/bell.qasm", &long).await;
    let versions = format!("{bell}/versions");
    let start = json!({"message": "Start"});
    folder.ask(Method::POST, &versions, start).await;
    let content = json!({"content": longer});
    folder
        .ask(Method::PUT, &format!("{bell}/content"), content)
        .await;
    folder
        .ask(Method::POST, &versions, json!({"message": ""}))
        .await;
    folder.add_file("new.qasm", "qubit q;\n").await;

    let bundle = folder.ask_for_bundle(address, None).await;
    std::fs::write(computer.path().join("files.bundle"), bundle).unwrap();
    git(&["clone", "--quiet", "files.bundle", "cloned"]);
    let in_clone = |arguments: &[&str]| git(&[&["-C", "cloned"], arguments].concat());
    in_clone(&["fsck", "--strict"]);
    let log = in_clone(&["log", "--format=%an: %s"]);
    std::fs::write(computer.path().join("cloned/code.qasm"), "import os as o").unwrap();
    in_clone(&["add", "."]);
    in_clone(&["commit", "--quiet", "--message=Add code"]);
    in_clone(&["bundle", "create", "--quiet", "../back.bundle", "--all"]);
    let back = std::fs::read(computer.path().join("back.bundle")).unwrap();
    let taken = other.ask_for_bundle(address, Some(back)).await;
    let taken: Value = serde_json::from_slice(&taken).unwrap();

    assert_eq!(
        log.lines().collect::<Vec<_>>(),
        [
            "qrace-cloud: Change what has no version yet",
            "ada: Change pairs/bell.qasm",
            "ada: Start"
        ]
    );
    assert_eq!(other.list_paths().await, ["new.qasm", "pairs/bell.qasm"]);
    assert_eq!(taken["refused"][0]["path"], "code.qasm", "{taken}");
    assert_eq!(taken["refused"][0]["line"], 1, "{taken}");
    let bell = format!("/{}", taken["files"][1]["id"].as_str().unwrap());
    assert_eq!(other.read(&bell).await["content"], longer);
    let versions = other.read(&format!("{bell}/versions")).await;
    let versions = versions["data"].as_array().unwrap();
    let messages: Vec<_> = versions.iter().map(|version| &version["message"]).collect();
    assert_eq!(messages, ["Change pairs/bell.qasm", "Start"]);
    let first = format!("{bell}/versions/{}", versions[1]["id"].as_str().unwrap());
    assert_eq!(other.read(&first).await["content"], long);
}

#[tokio::test]
async fn a_history_of_more_versions_than_a_project_may_have_is_refused() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let address = shared.cloud.serve().await;
    let computer = tempfile::tempdir().unwrap();
    // As `git fast-import` reads commits, which change an empty file to one of a space and back.
    let commits = (0..=10_000).map(|index| {
        let space = " ".repeat(index % 2);
        let length = space.len();
        format!("commit refs/heads/main\ncommitter a <> {index} +0000\ndata 0\nM 644 inline a.qasm\ndata {length}\n{space}\n")
    });
    std::fs::write(computer.path().join("commits"), commits.collect::<String>()).unwrap();
    run_git(
        computer.path(),
        &["init", "--quiet", "--initial-branch=main"],
    );
    import_commits(computer.path(), "commits");
    run_git(
        computer.path(),
        &["bundle", "create", "--quiet", "long.bundle", "--all"],
    );

    let bundle = std::fs::read(computer.path().join("long.bundle")).unwrap();
    let answer = folder.ask_for_bundle(address, Some(bundle)).await;
    let answer: Value = serde_json::from_slice(&answer).unwrap();

    let detail = answer["refused"][0]["detail"].as_str().unwrap_or_default();
    assert!(detail.contains("at most 10000 versions"), "{answer}");
    assert!(folder.list_paths().await.is_empty());
}

#[tokio::test]
async fn what_is_no_whole_bundle_is_refused() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let address = shared.cloud.serve().await;
    let no_pack = "# v2 git bundle\n\nPACK".as_bytes();
    let part = b"# v2 git bundle\n-0123456789012345678901234567890123456789 Start\n\n";

    for (bundle, reason) in [
        (&b"PK\x03\x04"[..], "the file is no git bundle"),
        (no_pack, "the git bundle is damaged"),
        (part, "does not have the whole history"),
    ] {
        let answer = folder.ask_for_bundle(address, Some(bundle.to_vec())).await;

        let answer = String::from_utf8(answer).unwrap();
        assert!(answer.contains(reason), "{answer}");
    }
    assert!(folder.list_paths().await.is_empty());
}

#[tokio::test]
async fn a_version_is_made_when_something_has_changed_or_is_said() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let bell = folder.add_file("bell.qasm", "h q;").await;
    let versions = format!("{bell}/versions");
    let keep = async |message: &str| {
        let body = json!({"message": message});
        let answer = folder.ask(Method::POST, &versions, body).await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        answer.json()
    };

    let first = keep("").await;
    let same = keep("").await;
    let named = keep("Works").await;
    let content = json!({"content": "x q;"});
    folder
        .ask(Method::PUT, &format!("{bell}/content"), content)
        .await;
    keep("").await;

    assert_eq!(first, same);
    let list = folder.read(&versions).await;
    let list = list["data"].as_array().unwrap();
    assert_eq!(list.len(), 3, "{list:?}");
    assert!(list.iter().any(|version| version["id"] == named["id"]));
    assert_eq!(named["author"], "ada@example.com");
    let id = first["id"].as_str().unwrap();
    let old = folder.read(&format!("{versions}/{id}")).await;
    assert_eq!(old["content"], "h q;");
    assert_eq!(folder.read("").await["used_bytes"], 16);
    folder
        .ask(Method::DELETE, &format!("{versions}/{id}"), json!({}))
        .await;
    assert_eq!(folder.read("").await["used_bytes"], 12);
}

#[tokio::test]
async fn an_administrator_who_is_no_member_reads_no_files() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;

    assert_eq!(root.get(&folder.path).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_members_hear_what_changes_and_where_others_write() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let eve = shared.sign_in("eve").await;
    let folder = Folder::open(&ada).await;
    let bell = folder.add_file("bell.qasm", "h q;").await;
    let address = shared.cloud.serve().await;
    let mut of_ada = watch(address, &ada.cookie).await.bytes_stream();
    let mut of_eve = watch(address, &eve.cookie).await.bytes_stream();

    let selection = json!({"anchor": 1, "head": 3});
    let cursor = json!({"client_id": "page", "selection": selection});
    folder
        .ask(Method::POST, &format!("{bell}/cursor"), cursor)
        .await;
    let content = json!({"content": "x q;"});
    folder
        .ask(Method::PUT, &format!("{bell}/content"), content)
        .await;
    folder.ask(Method::DELETE, &bell, json!({})).await;

    let shown = read_change(&of_ada.next().await.unwrap().unwrap());
    assert_eq!(shown["kind"], "cursor");
    assert_eq!(shown["email"], "ada@example.com");
    assert_eq!(shown["selection"], selection);
    let changed = read_change(&of_ada.next().await.unwrap().unwrap());
    assert_eq!(
        (&changed["id"], &changed["revision"]),
        (&json!(bell[1..]), &json!(1))
    );
    let deleted = read_change(&of_ada.next().await.unwrap().unwrap());
    assert_eq!(deleted["kind"], "file");
    assert_eq!(deleted["id"], bell[1..]);
    assert!(deleted.get("revision").is_none());
    let nothing = tokio::time::timeout(Duration::from_millis(200), of_eve.next()).await;
    assert!(nothing.is_err(), "{nothing:?}");
}

#[tokio::test]
async fn files_are_in_the_data_of_their_writer_and_go_with_them() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let new = json!({"name": "Qubits", "owner_email": "root@example.com"});
    let project = root.change(Method::POST, "/api/v1/projects", &new).await;
    let id = project.json()["id"].as_str().unwrap().to_owned();
    let email = json!({"email": "ada@example.com"});
    let members = format!("/api/v1/projects/{id}/members");
    root.change(Method::POST, &members, &email).await;
    let own = Folder::open(&ada).await;
    own.add_file("own.qasm", BELL).await;
    let common = Folder::open_of(&ada, &id);
    let file = common.add_file("common.qasm", "").await;
    let versions = format!("{file}/versions");
    common.ask(Method::POST, &versions, json!({})).await;

    let data = ada.get("/api/v1/me/data").await.json();
    let files = data["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "{files:?}");
    assert_eq!(files[1]["path"], "own.qasm");
    assert_eq!(files[1]["content"], BELL);
    assert_eq!(data["file_versions"].as_array().unwrap().len(), 1);
    let gone = ada.change(Method::DELETE, "/api/v1/me", &json!({})).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT, "{}", gone.body);
    let kept = Folder::open_of(&root, &id).list_paths().await;
    assert_eq!(kept, ["common.qasm"]);
    let kept = Folder::open_of(&root, &id).read(&versions).await;
    assert!(kept["data"][0].get("author").is_none(), "{kept}");
}

#[tokio::test]
async fn files_of_a_project_that_one_has_left_are_not_in_ones_data() {
    let shared = SharedCloud::start().await;
    let root = shared.sign_in("root").await;
    let ada = shared.sign_in("ada").await;
    let new = json!({"name": "Qubits", "owner_email": "root@example.com"});
    let project = root.change(Method::POST, "/api/v1/projects", &new).await;
    let id = project.json()["id"].as_str().unwrap().to_owned();
    let members = format!("/api/v1/projects/{id}/members");
    let email = json!({"email": "ada@example.com"});
    root.change(Method::POST, &members, &email).await;
    let common = Folder::open_of(&ada, &id);
    let file = common.add_file("common.qasm", BELL).await;
    common
        .ask(Method::POST, &format!("{file}/versions"), json!({}))
        .await;
    let ada_id = ada.get("/api/v1/me").await.json()["id"].clone();
    let member = format!("{members}/{}", ada_id.as_str().unwrap());
    let left = ada.change(Method::DELETE, &member, &json!({})).await;
    assert_eq!(left.status, StatusCode::NO_CONTENT, "{}", left.body);

    let data = ada.get("/api/v1/me/data").await.json();

    assert_eq!(data["files"], json!([]));
    assert_eq!(data["file_versions"], json!([]));
}

#[tokio::test]
async fn changes_of_a_day_ago_are_forgotten_and_the_file_stays() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let folder = Folder::open(&ada).await;
    let bell = folder.add_file("bell.qasm", "h q;").await;
    let changes = format!("{bell}/changes");
    let change = write_change("page", 0, &json!([[4, "x q;"]]));
    folder.ask(Method::POST, &changes, change).await;
    shared
        .cloud
        .run_sql("UPDATE file_changes SET created_at = created_at - 90000000")
        .await;

    shared.cloud.cloud.clean_up().await;

    let missed = format!("{}{changes}?since=0", folder.path);
    assert_eq!(ada.get(&missed).await.status, StatusCode::GONE);
    assert_eq!(folder.read(&bell).await["content"], "x q;");
}
