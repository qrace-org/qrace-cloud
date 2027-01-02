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

//! `qrace-runner register`, against a cloud that takes one token

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use qrace_runner::libs::cloud::PublicKey;
use serde_json::{Value, json};
use tokio::net::TcpListener;

const PROGRAM: &str = env!("CARGO_BIN_EXE_qrace-runner");
const TOKEN: &str = "qrace_reg_loke.secret";
const SETTING: &str = "QRACE_RUNNER_CLOUD_URL";

/// What the runners sent to a cloud
type Registrations = Arc<Mutex<Vec<Value>>>;

/// A cloud, and the folder of a runner whose instance `loke` is there already
struct Lab {
    url: String,
    registrations: Registrations,
    folder: tempfile::TempDir,
}

impl Lab {
    async fn start() -> Self {
        let registrations = Registrations::default();
        let folder = tempfile::tempdir().unwrap();
        write_instance(folder.path());
        Self {
            url: start_cloud(registrations.clone()).await,
            registrations,
            folder,
        }
    }

    /// Runs the command for the instances of the folder
    fn register(&self, more: &[&str]) -> Output {
        Command::new(PROGRAM)
            .args(["register", "--url", &self.url, "--folder"])
            .arg(self.folder.path())
            .args(more)
            .output()
            .unwrap()
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.folder.path().join("loke").join(file)).unwrap()
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Makes an instance with a setting before the address of the cloud, and one after it
fn write_instance(folder: &Path) {
    let folder = folder.join("loke");
    std::fs::create_dir(&folder).unwrap();
    let settings = format!(
        "QRACE_RUNNER_DEFAULT_PREFIX=loke\n# {SETTING}=https://cloud.example.com/api/v1\nQRACE_RUNNER_JWT_SECRET=secret\n\
         QRACE_RUNNER_PRIVATE_KEY_FILE={}\nQRACE_RUNNER_CLOUD_PUBLIC_KEY_PATH={}\n",
        fixture("private-runner-key.pem").display(),
        folder.join("cloud.pem").display()
    );
    let file = folder.join("runner.env");
    std::fs::write(&file, settings).unwrap();
    std::fs::set_permissions(&file, PermissionsExt::from_mode(0o640)).unwrap();
}

/// Starts a cloud, and gives its address
async fn start_cloud(registrations: Registrations) -> String {
    let take = async |State(registrations): State<Registrations>, body: String| {
        let new: Value = serde_json::from_str(&body).unwrap();
        if new["token"] != TOKEN {
            let refusal = json!({"detail": "the token is of no use"});
            return (StatusCode::FORBIDDEN, refusal.to_string());
        }
        registrations.lock().unwrap().push(new);
        (StatusCode::OK, json!({"device": "loke"}).to_string())
    };
    let router = Router::new()
        .route("/api/v1/public-key", get(async || read_cloud_key()))
        .route("/api/v1/registrations", post(take))
        .with_state(registrations);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await });
    url
}

fn read_cloud_key() -> String {
    std::fs::read_to_string(fixture("cloud_public_key.pem")).unwrap()
}

fn read_error(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_instance_that_is_there_is_not_registered_as_a_twin() {
    let lab = Lab::start().await;
    let fingerprint = PublicKey::from_pem(&read_cloud_key()).unwrap();
    let fingerprint = fingerprint.fingerprint().unwrap();

    let more = ["--token", TOKEN, "--fingerprint", &fingerprint];
    let output = lab.register(&[&more[..], &["--twin-of", "thor.env"]].concat());

    assert!(read_error(&output).contains("--twin-of would make no twin"));
    assert!(lab.registrations.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_runner_shows_its_key_and_keeps_that_of_the_cloud() {
    let lab = Lab::start().await;
    let cloud_key = PublicKey::from_pem(&read_cloud_key()).unwrap();
    let fingerprint = cloud_key.fingerprint().unwrap();

    let output = lab.register(&["--token", TOKEN, "--fingerprint", &fingerprint]);

    assert!(output.status.success(), "{output:?}");
    let sent = lab.registrations.lock().unwrap()[0].clone();
    let key = PublicKey::from_pem(sent["public_key"].as_str().unwrap()).unwrap();
    let message = format!(
        "register|{TOKEN}|{}|{fingerprint}",
        key.fingerprint().unwrap()
    );
    assert!(key.verify(message.as_bytes(), sent["signature"].as_str().unwrap()));
    assert_eq!(lab.read("cloud.pem"), cloud_key.to_pem().unwrap());
    let settings = lab.read("runner.env");
    let expected = format!(
        "DEFAULT_PREFIX=loke\n{SETTING}={}/api/v1\nQRACE_RUNNER_JWT",
        lab.url
    );
    assert!(settings.contains(&expected), "{settings}");
    for file in ["runner.env", "cloud.pem"] {
        let metadata = std::fs::metadata(lab.folder.path().join("loke").join(file)).unwrap();
        assert_eq!(metadata.permissions().mode() & 0o777, 0o640, "{file}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_runner_that_is_refused_stays_as_it_was() {
    let lab = Lab::start().await;
    let before = lab.read("runner.env");

    for (arguments, reason) in [
        (
            &["--token", "qrace_reg_loke.old"][..],
            "the token is of no use",
        ),
        (&["--token", "hello"], "this is no token"),
        (&["--token", "qrace_reg_../loke.secret"], "this is no token"),
        (
            &["--token", TOKEN, "--fingerprint", "00"],
            "this is another cloud",
        ),
        (
            &["--token", TOKEN, "--url", "http://cloud.example.com"],
            "https://",
        ),
    ] {
        let error = read_error(&lab.register(arguments));
        assert!(error.contains(reason), "{error}");
    }

    assert_eq!(lab.read("runner.env"), before);
    let files = std::fs::read_dir(lab.folder.path().join("loke")).unwrap();
    assert_eq!(files.count(), 1, "nothing is left beside the settings");
    assert!(lab.registrations.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_is_not_used_up_by_a_runner_that_cannot_keep_the_key_of_the_cloud() {
    let lab = Lab::start().await;
    let settings = lab
        .read("runner.env")
        .replace("/cloud.pem", "/gone/cloud.pem");
    std::fs::write(lab.folder.path().join("loke/runner.env"), settings).unwrap();

    let error = read_error(&lab.register(&["--token", TOKEN]));

    assert!(error.contains("/gone/cloud.pem"), "{error}");
    assert!(lab.registrations.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_in_another_place_are_named_and_are_of_the_device_of_the_token() {
    let lab = Lab::start().await;
    let env_file = lab.folder.path().join("lab.env");
    std::fs::rename(lab.folder.path().join("loke/runner.env"), &env_file).unwrap();
    let register = |token| {
        Command::new(PROGRAM)
            .args(["register", "--url", &lab.url, "--token", token])
            .arg("--env-file")
            .arg(&env_file)
            .output()
            .unwrap()
    };

    let error = read_error(&register("qrace_reg_thor.secret"));
    let output = register(TOKEN);

    assert!(error.contains("the token is for 'thor'"), "{error}");
    assert!(output.status.success(), "{output:?}");
    let settings = std::fs::read_to_string(&env_file).unwrap();
    let expected = format!("\n{SETTING}={}/api/v1\n", lab.url);
    assert!(settings.contains(&expected), "{settings}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_computer_without_an_instance_gets_one_of_the_name_in_the_token() {
    let lab = Lab::start().await;
    std::fs::remove_dir_all(lab.folder.path().join("loke")).unwrap();
    let package = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = install(package.path());

    let output = Command::new(program)
        .args(["register", "--url", &lab.url, "--token", TOKEN])
        .args(["--device", "sim_1q", "--folder"])
        .arg(lab.folder.path())
        .output()
        .unwrap();

    assert!(output.status.success(), "{output:?}");
    assert_eq!(lab.registrations.lock().unwrap().len(), 1);
    let settings = lab.read("runner.env");
    assert!(
        settings.contains("QRACE_RUNNER_DEFAULT_PREFIX=loke\n"),
        "{settings}"
    );
    assert!(
        settings.contains(&format!("\n{SETTING}={}/api/v1\n", lab.url)),
        "{settings}"
    );
}

/// Puts the program and what it makes instances of into a folder, as a package does, and gives where the program is
fn install(folder: &Path) -> PathBuf {
    let program = folder.join("bin/qrace-runner");
    std::fs::create_dir_all(folder.join("bin")).unwrap();
    // A link, as Linux starts no program that is still being written, by a process that another test starts.
    std::fs::hard_link(PROGRAM, &program).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("pkg/share.sh");
    let share = folder.join("share/qrace-runner");
    let gathered = Command::new(script).arg(share).status().unwrap();
    assert!(gathered.success());
    program
}
