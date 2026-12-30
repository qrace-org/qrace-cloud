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

//! The runner's speed and memory against the baseline recorded on the same machine, so that
//! a change neither slows it nor grows it
//!
//! Run by hand before a merge, with a release build, as the numbers are the machine's:
//!
//! ```sh
//! cargo test --release -p qrace-runner --test performance -- --ignored --nocapture
//! ```
//!
//! It fails if a measure is more than a tenth worse than the baseline,
//! `tests/fixtures/performance/baseline.csv` (an Apple M2 Pro's), or the file
//! `QRACE_RUNNER_PERF_BASELINE` names.
//! `QRACE_RUNNER_PERF_RECORD=1` records the baseline instead. Each measure is the median of
//! `QRACE_RUNNER_PERF_RUNS` runs, 3 unless set; three take about seven minutes.
//!
//! With `QRACE_RUNNER_PERF_AGAINST`, the path of another build's `qrace-runner`, the baseline is that one, run in
//! turn with this one, so that a machine that slows meanwhile slows both. It takes twice as long,
//! and no baseline is read or recorded. `dev/compare_performance.sh` does so with a commit.

#[path = "performance/baseline.rs"]
mod baseline;
mod common;
#[path = "performance/http.rs"]
mod http;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use baseline::Measures;
use common::cloud::{MockCloud, fixture};
use common::{DEVICES, circuit, cloud_admin, cloud_user, decrypt_token, publish, settings, uuid4};
use http::{Connection, Wire, load, request};
use qrace_runner_db::Db;
use qrace_runner_supervisor::terminate;
use serde_json::{Value, json};

const USER: &str = "alice";
/// The API's starts timed, of a fresh folder each
const API_STARTS: usize = 5;
/// Requests of each endpoint timed one at a time, and again over 16 connections
const REQUESTS: usize = 1000;
const UPLOADS: usize = 300;
/// Rounds of requests over 16 connections, of which the fastest counts
const RATE_ROUNDS: usize = 3;
/// Jobs timed from upload to result one at a time, after one to warm up
const LATENCY_JOBS: usize = 30;
/// Jobs uploaded at once, timed until the last has its result
const QUEUED_JOBS: usize = 60;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "run by hand with --release: the baseline is a machine's"]
async fn performance_is_no_worse_than_the_baseline() {
    let runs: usize = env_or("QRACE_RUNNER_PERF_RUNS", "3")
        .parse()
        .expect("a number of runs");
    let cloud = MockCloud::start().await;
    let own = Path::new(env!("CARGO_BIN_EXE_qrace-runner"));
    let (base, run) = if let Some(other) = std::env::var_os("QRACE_RUNNER_PERF_AGAINST") {
        // it is run in a folder of its own, where a relative path leads nowhere
        let other = std::fs::canonicalize(other).expect("the qrace-runner to compare with");
        measure_in_turn(&other, own, runs, &cloud.url).await
    } else {
        let run = measure_often(own, runs, &cloud.url).await;
        let file = baseline_file();
        if std::env::var_os("QRACE_RUNNER_PERF_RECORD").is_some() {
            baseline::write(&file, &run);
            println!("recorded {}", file.display());
            return;
        }
        (baseline::read(&file), run)
    };
    baseline::print(&base, &run);
    let worse = baseline::worse(&base, &run);
    assert!(
        worse.is_empty(),
        "worse than the baseline:\n{}",
        worse.join("\n")
    );
}

/// The medians of so many runs of a `qrace-runner`
async fn measure_often(binary: &Path, runs: usize, cloud_url: &str) -> Measures {
    let mut measures = Vec::new();
    for _ in 0..runs {
        measures.push(measure(binary, cloud_url).await);
    }
    baseline::medians(&measures)
}

/// The medians of so many runs of each of two `qrace-runner`, which take turns at being first
async fn measure_in_turn(
    other: &Path,
    own: &Path,
    runs: usize,
    cloud_url: &str,
) -> (Measures, Measures) {
    let mut of_other = Vec::new();
    let mut of_own = Vec::new();
    for run in 0..runs {
        if run % 2 == 0 {
            of_other.push(measure(other, cloud_url).await);
            of_own.push(measure(own, cloud_url).await);
        } else {
            of_own.push(measure(own, cloud_url).await);
            of_other.push(measure(other, cloud_url).await);
        }
    }
    (baseline::medians(&of_other), baseline::medians(&of_own))
}

/// The file of the baseline recorded on this machine
fn baseline_file() -> PathBuf {
    std::env::var_os("QRACE_RUNNER_PERF_BASELINE").map_or_else(
        || Path::new(env!("REPOSITORY_ROOT")).join("tests/fixtures/performance/baseline.csv"),
        PathBuf::from,
    )
}

/// All measures of one run of a `qrace-runner`
async fn measure(binary: &Path, cloud_url: &str) -> Measures {
    let mut measures = api(binary, cloud_url).await;
    measures.extend(runner(binary, cloud_url).await);
    measures
}

/// `qrace-runner serve` of one device: its start, memory, and the latency and rate of a few endpoints
async fn api(binary: &Path, cloud_url: &str) -> Measures {
    let mut starts = Vec::new();
    for _ in 0..API_STARTS {
        let (_folder, _process, _port, started) = serve(binary, cloud_url).await;
        starts.push(started.as_secs_f64());
    }
    starts.sort_by(f64::total_cmp);
    let mut measures = vec![("API start s".to_owned(), starts[API_STARTS / 2])];

    let (folder, process, port, _) = serve(binary, cloud_url).await;
    let settings = settings_of(folder.path(), 0, cloud_url, &[]);
    let db = Db::connect(&settings.booking_db_url)
        .await
        .expect("a database");
    publish(&db, &settings).await;
    measures.push((
        "API memory idle MiB".to_owned(),
        resident_mib(process.0.id()),
    ));
    // the jobs that GET /jobs lists
    load(port, wires(uploads(port, "", 100, &bell_job).await), 4).await;
    // each endpoint's path, and whether the cloud signs its requests
    let endpoints = [
        ("/health", false),
        ("/bookings/config", true),
        ("/static-properties", true),
        ("/jobs", true),
    ];
    for (path, is_signed) in endpoints {
        let make = || match is_signed {
            true => signed("GET", path),
            false => request("GET", path, &[], b""),
        };
        let requests = async |count: usize| (0..count).map(|_| make()).collect();
        let name = match path {
            "/jobs" => "GET /jobs of 100".to_owned(),
            _ => format!("GET {path}"),
        };
        measures.extend(timed(port, &name, REQUESTS, requests).await);
    }
    let uploads = async |count: usize| wires(uploads(port, "", count, &bell_job).await);
    measures.extend(timed(port, "POST /jobs of 10 circuits", UPLOADS, uploads).await);
    measures.push((
        "API memory after load MiB".to_owned(),
        resident_mib(process.0.id()),
    ));
    measures
}

/// `qrace-runner start` of a real device's config and a simulated qubit: its start, memory, and each
/// device's time from a job's upload to its result, and jobs a second
async fn runner(binary: &Path, cloud_url: &str) -> Measures {
    let folder = tempfile::tempdir().expect("a folder");
    let names = [DEVICES[0].0, DEVICES[1].0];
    let env_files: Vec<PathBuf> = [0, 1]
        .into_iter()
        .map(|device| {
            let own = folder.path().join(names[device]);
            std::fs::create_dir(&own).expect("a folder");
            let overrides = [
                ("MAX_IDLE_TIME", "600".to_owned()),
                ("DEFAULT_RECALIBRATION_INTERVAL", "86400".to_owned()),
                (
                    "CALIBRATION_NODE_CONFIG_FILE",
                    path(&fixture("chip_node_config.toml")),
                ),
                (
                    "CALIBRATION_DEVICE_CONFIG_FILE",
                    path(&fixture("chip_calib_device_config.toml")),
                ),
            ];
            let overrides: Vec<(&str, &str)> = overrides
                .iter()
                .map(|(key, value)| (*key, value.as_str()))
                .collect();
            settings(&own, DEVICES[device], cloud_url, &overrides);
            own.join(format!("{}.env", names[device]))
        })
        .collect();
    let port = free_port();
    let log = folder.path().join("qrace-runner.log");
    let mut command = command_runner(
        binary,
        &["start", "--port", &port.to_string()],
        &env_files,
        folder.path(),
    );
    command.stdout(File::create(&log).expect("a log"));
    let started = Instant::now();
    let process = Running(command.spawn().expect("qrace-runner start"));
    while std::fs::read_to_string(&log)
        .unwrap_or_default()
        .matches("worker is ready")
        .count()
        < 3
    {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the workers did not start"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    wait_for_health(port, started).await;
    let mut measures = vec![("runner start s".to_owned(), started.elapsed().as_secs_f64())];
    tokio::time::sleep(Duration::from_secs(3)).await;
    measures.push((
        "runner memory idle MiB".to_owned(),
        resident_mib(process.0.id()),
    ));
    let mut connection = Connection::open(port).await.expect("a connection");
    for (index, name) in names.iter().enumerate() {
        let prefix = if index == 0 {
            String::new()
        } else {
            format!("/{name}")
        };
        let submit = async |connection: &mut Connection| {
            let upload = uploads(port, &prefix, 1, &x_job).await.remove(0);
            let (status, body) = connection.exchange(&upload.1).await;
            assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
            upload.0
        };
        let job_id = submit(&mut connection).await;
        wait_for_result(&mut connection, &prefix, &job_id).await;
        let mut latencies = Vec::new();
        for _ in 0..LATENCY_JOBS {
            let sent = Instant::now();
            let job_id = submit(&mut connection).await;
            wait_for_result(&mut connection, &prefix, &job_id).await;
            latencies.push(sent.elapsed());
        }
        latencies.sort();
        measures.push((
            format!("{name} upload to result p50 ms"),
            millis(latencies[LATENCY_JOBS / 2]),
        ));
        measures.push((
            format!("{name} upload to result p95 ms"),
            millis(latencies[LATENCY_JOBS * 95 / 100]),
        ));
        let queue = uploads(port, &prefix, QUEUED_JOBS, &x_job).await;
        let sent = Instant::now();
        for (_, upload) in &queue {
            let (status, body) = connection.exchange(upload).await;
            assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
        }
        for (job_id, _) in &queue {
            wait_for_result(&mut connection, &prefix, job_id).await;
        }
        let rate = QUEUED_JOBS as f64 / sent.elapsed().as_secs_f64();
        measures.push((format!("{name} queued jobs/s"), rate));
    }
    measures.push((
        "runner memory after jobs MiB".to_owned(),
        resident_mib(process.0.id()),
    ));
    measures
}

/// The latency of so many requests one at a time, their 50 and 95th percentiles, after some
/// to warm up, and the best rate of a few rounds of them over 16 connections, which the
/// machine's other work slows by more than it does one connection
async fn timed(
    port: u16,
    name: &str,
    count: usize,
    make: impl AsyncFn(usize) -> Vec<Wire>,
) -> Measures {
    load(port, make(50).await, 1).await;
    let (_, mut latencies) = load(port, make(count).await, 1).await;
    latencies.sort();
    let at = |share: usize| millis(latencies[latencies.len() * share / 100]);
    let mut rate: f64 = 0.0;
    for _ in 0..RATE_ROUNDS {
        rate = rate.max(load(port, make(count).await, 16).await.0);
    }
    vec![
        (format!("API {name} p50 ms"), at(50)),
        (format!("API {name} p95 ms"), at(95)),
        (format!("API {name} x16 req/s"), rate),
    ]
}

/// A running `qrace-runner`, stopped when dropped
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        terminate(&mut self.0);
        let _ = self.0.wait();
    }
}

/// `qrace-runner serve` of the first test device in a fresh folder, once `/health` answers, and how
/// long that took
async fn serve(binary: &Path, cloud_url: &str) -> (tempfile::TempDir, Running, u16, Duration) {
    let folder = tempfile::tempdir().expect("a folder");
    settings_of(folder.path(), 0, cloud_url, &[]);
    let env_file = folder.path().join(format!("{}.env", DEVICES[0].0));
    let port = free_port();
    let mut command = command_runner(
        binary,
        &["serve", "--port", &port.to_string()],
        &[env_file],
        folder.path(),
    );
    let started = Instant::now();
    let process = Running(command.spawn().expect("qrace-runner serve"));
    wait_for_health(port, started).await;
    (folder, process, port, started.elapsed())
}

/// The command of a `qrace-runner` with the arguments and env files, run in the folder
fn command_runner(
    binary: &Path,
    arguments: &[&str],
    env_files: &[PathBuf],
    folder: &Path,
) -> Command {
    let mut command = Command::new(binary);
    command.args(arguments);
    for file in env_files {
        command.arg("--env-file").arg(file);
    }
    command
        .env_clear()
        .current_dir(folder)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// The settings of the test device of the index
fn settings_of(
    folder: &Path,
    device: usize,
    cloud_url: &str,
    extra: &[(&str, &str)],
) -> qrace_runner_config::DeviceSettings {
    settings(folder, DEVICES[device], cloud_url, extra)
        .default_device()
        .clone()
}

/// Waits until the API started at the time answers
async fn wait_for_health(port: u16, started: Instant) {
    let health = request("GET", "/health", &[], b"");
    loop {
        if let Ok(mut connection) = Connection::open(port).await
            && connection.exchange(&health).await.0 == 200
        {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the API did not start"
        );
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

/// Waits until the job has its result
async fn wait_for_result(connection: &mut Connection, prefix: &str, job_id: &str) {
    let path = format!("{prefix}/jobs/{job_id}");
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let view = request("GET", &path, &cloud_admin().headers("GET", &path), b"");
        let (status, body) = connection.exchange(&view).await;
        let job: Value = serde_json::from_slice(&body).expect("a job");
        assert_eq!(status, 200, "{job}");
        match job["status"].as_str() {
            Some("successful") => return,
            Some("pending" | "executing") => {}
            _ => panic!("{job}"),
        }
        assert!(Instant::now() < deadline, "{job}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Uploads of so many new jobs to the device of the path's prefix, each with its job's id,
/// their tokens fetched first
async fn uploads(
    port: u16,
    prefix: &str,
    count: usize,
    job: &dyn Fn(&str) -> Value,
) -> Vec<(String, Wire)> {
    let mut connection = Connection::open(port).await.expect("a connection");
    let mut uploads = Vec::new();
    for _ in 0..count {
        let job_id = uuid4();
        let path = format!("{prefix}/token");
        let body = json!({"user_id": USER, "job_id": job_id}).to_string();
        let mut headers = cloud_user(USER).headers("POST", &path);
        headers.push(("content-type".to_owned(), "application/json".to_owned()));
        let (status, answer) = connection
            .exchange(&request("POST", &path, &headers, body.as_bytes()))
            .await;
        assert_eq!(status, 200, "{}", String::from_utf8_lossy(&answer));
        let answer: Value = serde_json::from_slice(&answer).expect("a token");
        let token = decrypt_token(answer["access_token"].as_str().unwrap_or_default());
        let content = format!(
            "--b\r\ncontent-disposition: form-data; name=\"upload_file\"; \
             filename=\"job.json\"\r\ncontent-type: application/json\r\n\r\n{}\r\n--b--\r\n",
            job(&job_id)
        );
        let headers = [
            ("authorization".to_owned(), format!("Bearer {token}")),
            (
                "content-type".to_owned(),
                "multipart/form-data; boundary=b".to_owned(),
            ),
        ];
        let path = format!("{prefix}/jobs");
        uploads.push((job_id, request("POST", &path, &headers, content.as_bytes())));
    }
    uploads
}

/// The requests of the uploads, without their job ids
fn wires(uploads: Vec<(String, Wire)>) -> Vec<Wire> {
    uploads.into_iter().map(|(_, wire)| wire).collect()
}

/// A job of ten Bell circuits, as the API's upload is timed with
fn bell_job(job_id: &str) -> Value {
    let bell = circuit(
        "bell",
        "h $0;\ncz $0, $1;\nc[0] = measure $0;\nc[1] = measure $1;",
        2,
    );
    json!({"job_id": job_id, "params": {"circuits": vec![bell; 10], "shots": 1024}})
}

/// A job of one X and a measurement, which the devices run
fn x_job(job_id: &str) -> Value {
    let x = circuit("x", "x $0;\nc[0] = measure $0;", 1);
    json!({"job_id": job_id, "params": {"circuits": [x], "shots": 1024, "meas_level": 2}})
}

/// A request signed for the test user, without a body
fn signed(method: &str, path: &str) -> Wire {
    request(method, path, &cloud_user(USER).headers(method, path), b"")
}

/// The resident memory of the process and its descendants
fn resident_mib(pid: u32) -> f64 {
    let table = Command::new("ps")
        .args(["-axo", "pid=,ppid=,rss="])
        .output()
        .expect("ps");
    let rows: Vec<[u32; 3]> = String::from_utf8_lossy(&table.stdout)
        .lines()
        .filter_map(|line| {
            let mut numbers = line
                .split_whitespace()
                .filter_map(|number| number.parse().ok());
            Some([numbers.next()?, numbers.next()?, numbers.next()?])
        })
        .collect();
    let mut family = vec![pid];
    loop {
        let more: Vec<u32> = rows
            .iter()
            .filter(|[child, parent, _]| family.contains(parent) && !family.contains(child))
            .map(|[child, _, _]| *child)
            .collect();
        if more.is_empty() {
            break;
        }
        family.extend(more);
    }
    let kib: u32 = rows
        .iter()
        .filter(|[child, _, _]| family.contains(child))
        .map(|[_, _, rss]| rss)
        .sum();
    f64::from(kib) / 1024.0
}

/// A port that nothing listens on
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .port()
}

/// The duration in milliseconds
fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// The path as text
fn path(file: &Path) -> String {
    file.display().to_string()
}

/// The environment variable, or the default where it is not set
fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}
