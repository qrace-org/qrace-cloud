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

//! The programs of a cloud and of a runner with a simulated chip, as their computers run them, and all that they write.

use std::fs::{self, OpenOptions};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::database::TestDatabase;

const CLOUD: &str = env!("CARGO_BIN_EXE_qrace-cloud");
/// Names the folder of `qrace-runner`, if it is not where a checkout builds it.
const FOLDER_VARIABLE: &str = "QRACE_PROGRAMS";
const BUILT_RUNNER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../runner/target/debug");
const DEVICE: &str = "sim_2q";
const PATIENCE: Duration = Duration::from_secs(120);

/// A cloud and a runner, each with a database, and whatever else they write in one folder.
pub struct Programs {
    pub cloud_address: SocketAddr,
    pub cloud_database: TestDatabase,
    pub runner_database: TestDatabase,
    folder: TempDir,
    runner_port: u16,
    cloud: Option<Child>,
    runner: Option<Child>,
}

/// One of the processes of a runner, by what is in its command.
#[derive(Clone, Copy)]
pub enum RunnerProcess {
    Api,
    /// What compiles and runs the circuits.
    HeavyWorker,
    /// What works out the results.
    LightWorker,
}

impl Programs {
    /// Registers a runner with a new cloud, and starts both.
    pub async fn start() -> Self {
        let mut programs = Self {
            cloud_address: SocketAddr::from(([127, 0, 0, 1], find_port())),
            cloud_database: TestDatabase::create().await,
            runner_database: TestDatabase::create().await,
            folder: tempfile::tempdir().unwrap(),
            runner_port: find_port(),
            cloud: None,
            runner: None,
        };
        programs.configure();
        programs.start_cloud().await;
        let command = programs.run_cloud(&["new-chip", DEVICE]);
        let words = command.split_whitespace().skip(1);
        let own = ["--device", DEVICE, "--folder", "."];
        let mut register = programs.command(&find_runner());
        run(register.args(words).args(own));
        programs.start_runner().await;
        programs
    }

    /// Starts again what does not run.
    pub async fn start_again(&mut self) {
        if self.cloud.is_none() {
            self.start_cloud().await;
        }
        if self.runner.is_none() {
            self.start_runner().await;
        }
    }

    /// Has the cloud's program do something, and gives what it printed.
    pub fn run_cloud(&self, words: &[&str]) -> String {
        run(self.command(Path::new(CLOUD)).args(words))
    }

    /// Holds a process of the runner where it is, so that jobs come no further than to it.
    pub fn hold(&self, process: RunnerProcess) {
        self.signal(process, "-STOP");
    }

    /// Lets a process that is held go on.
    pub fn release(&self, process: RunnerProcess) {
        self.signal(process, "-CONT");
    }

    /// Ends the cloud, as if its power had failed.
    pub fn kill_cloud(&mut self) {
        let mut cloud = self.cloud.take().unwrap();
        cloud.kill().unwrap();
        cloud.wait().unwrap();
    }

    /// Ends the runner with all its processes, as if its power had failed.
    pub fn kill_runner(&mut self) {
        let children = self.find_runner_processes();
        let mut runner = self.runner.take().unwrap();
        let id = runner.id().to_string();
        let mut kill = Command::new("kill");
        kill.args(["-KILL", &id]);
        run(kill.args(children.iter().map(|(id, _)| id)));
        runner.wait().unwrap();
    }

    /// The names of the files and tables that have a text in them, of whatever the programs have written so far, sorted.
    pub async fn find(&self, text: &str) -> Vec<String> {
        let mut found = Vec::new();
        for file in list_files(self.folder.path()) {
            if has_text(&fs::read(&file).unwrap(), text) {
                let name = file.strip_prefix(self.folder.path()).unwrap();
                found.push(name.display().to_string());
            }
        }
        for (owner, database) in [
            ("cloud", &self.cloud_database),
            ("runner", &self.runner_database),
        ] {
            for (name, content) in database.read().await {
                if has_text(&content, text) {
                    found.push(format!("the database of the {owner}: {name}"));
                }
            }
        }
        found.sort();
        found
    }

    /// How many files there are below a folder of the programs.
    pub fn count_files(&self, name: &str) -> usize {
        list_files(&self.folder.path().join(name)).len()
    }

    fn configure(&self) {
        let (address, url) = (self.cloud_address, &self.cloud_database.url);
        let text = format!(
            "database.url = \"{url}\"\n[server]\nurl = \"http://{address}\"\naddress = \"{address}\"\nfolder = \"cloud\"\n\
             [accounts]\nqpu_seconds = 600\n[limits]\nrequests_per_minute = 100000\n"
        );
        fs::write(self.folder.path().join("cloud.toml"), text).unwrap();
    }

    async fn start_cloud(&mut self) {
        let mut command = self.command(Path::new(CLOUD));
        command.arg("start").env("RUST_LOG", "debug");
        self.cloud = Some(self.spawn(&mut command, "cloud.log"));
        let health = format!("http://{}/api/v1/health", self.cloud_address);
        wait_for("the cloud", async || is_there(&health).await).await;
    }

    async fn start_runner(&mut self) {
        let mut command = self.command(&find_runner());
        command.args(["start", "--host", "127.0.0.1"]);
        command.args(["--port", &self.runner_port.to_string()]);
        command.args(["--env-file", &format!("{DEVICE}/runner.env")]);
        // Both take the path after the slashes, of which the runner has one more.
        let url = self.runner_database.url.replace("sqlite://", "sqlite:///");
        command.env("QRACE_RUNNER_BOOKING_DB_URL", url);
        command.env("QRACE_RUNNER_LOG_LEVEL", "DEBUG");
        // A job that was cut off fails after that.
        command.env("QRACE_RUNNER_MAX_EXECUTION_TIME", "20");
        // Who books keeps the chip to themselves.
        command.env("QRACE_RUNNER_MAX_IDLE_TIME", "3600");
        self.runner = Some(self.spawn(&mut command, "runner.log"));
        let health = format!("http://127.0.0.1:{}/", self.runner_port);
        wait_for("the runner", async || is_there(&health).await).await;
    }

    /// A command of a program, in the folder of both.
    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        command.current_dir(self.folder.path());
        command
    }

    /// Starts a program that adds what it says to a file.
    fn spawn(&self, command: &mut Command, log: &str) -> Child {
        let log = self.folder.path().join(log);
        let log = OpenOptions::new().create(true).append(true).open(log);
        let log = log.unwrap();
        command
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap());
        command.stderr(log).spawn().unwrap()
    }

    fn signal(&self, process: RunnerProcess, signal: &str) {
        let word = match process {
            RunnerProcess::Api => " serve ",
            RunnerProcess::HeavyWorker => " --kind heavy",
            RunnerProcess::LightWorker => " --kind light",
        };
        let children = self.find_runner_processes();
        let held = children.iter().filter(|(_, line)| line.contains(word));
        let ids: Vec<&str> = held.map(|(id, _)| id.as_str()).collect();
        assert!(!ids.is_empty(), "there is no{word} in {children:?}");
        run(Command::new("kill").arg(signal).args(ids));
    }

    /// The id and the command of each process that the runner has started.
    fn find_runner_processes(&self) -> Vec<(String, String)> {
        let id = self.runner.as_ref().unwrap().id().to_string();
        let all = run(Command::new("ps").args(["-A", "-o", "pid=,ppid=,args="]));
        let split = |line: &str| {
            let (own, rest) = line.trim().split_once(' ')?;
            let (parent, command) = rest.trim().split_once(' ')?;
            (parent == id).then(|| (own.to_owned(), command.to_owned()))
        };
        all.lines().filter_map(split).collect()
    }
}

impl Drop for Programs {
    fn drop(&mut self) {
        if self.runner.is_some() {
            self.kill_runner();
        }
        if self.cloud.is_some() {
            self.kill_cloud();
        }
    }
}

/// Asks again and again until something is so.
///
/// # Panics
///
/// If it is not within two minutes.
pub async fn wait_for(what: &str, is_so: impl AsyncFn() -> bool) {
    let end = Instant::now() + PATIENCE;
    while !is_so().await {
        assert!(Instant::now() < end, "waited too long for {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn find_runner() -> PathBuf {
    let folder = std::env::var_os(FOLDER_VARIABLE).unwrap_or_else(|| BUILT_RUNNER.into());
    Path::new(&folder).join("qrace-runner")
}

fn find_port() -> u16 {
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    free.local_addr().unwrap().port()
}

/// Runs a command to its end, and gives what it printed.
fn run(command: &mut Command) -> String {
    let output = command.output().unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}: {errors}");
    String::from_utf8(output.stdout).unwrap()
}

async fn is_there(url: &str) -> bool {
    reqwest::get(url).await.is_ok()
}

fn list_files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap().map(Result::unwrap);
    let list = |entry: fs::DirEntry| match entry.file_type().unwrap() {
        kind if kind.is_dir() => list_files(&entry.path()),
        kind if kind.is_file() => vec![entry.path()],
        _ => Vec::new(),
    };
    entries.flat_map(list).collect()
}

fn has_text(content: &[u8], text: &str) -> bool {
    content
        .windows(text.len())
        .any(|part| part == text.as_bytes())
}
