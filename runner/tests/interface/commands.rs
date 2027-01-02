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

//! The command's arguments, and the processes `qrace-runner start` runs

use std::ffi::OsString;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::process::Command as Process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use qrace_runner::cli::start::worker_specs;
use qrace_runner::cli::{self, Command, WorkerKind};
use qrace_runner::libs::config::{Devices, SettingsContext};
use qrace_runner::libs::supervisor::{
    ApiHealth, ApiProcess, RestartBackOff, SupervisedWorker, Timing, format_line, read_line,
    supervise, terminate,
};

const PROVISION_SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/scripts/provision.sh");

/// The arguments as the process gets them
fn arguments(arguments: &[&str]) -> Vec<OsString> {
    arguments.iter().map(OsString::from).collect()
}

/// The command of the line, which must be valid
fn parse(line: &[&str]) -> Command {
    cli::parse(arguments(line))
        .expect("valid arguments")
        .command
}

#[test]
fn worker_takes_its_kind_and_each_env_file() {
    let command = parse(&[
        "worker",
        "--kind",
        "light",
        "--env-file",
        "a.env",
        "--env-file",
        "b.env",
    ]);

    let Command::Worker(args) = command else {
        panic!("a worker");
    };
    assert_eq!(args.kind, WorkerKind::Light);
    assert_eq!(
        args.env.env_files,
        [PathBuf::from("a.env"), PathBuf::from("b.env")]
    );
    assert_eq!(args.device, None);
}

#[test]
fn start_runs_one_light_worker_unless_told() {
    let Command::Start(args) = parse(&["start"]) else {
        panic!("start");
    };

    assert_eq!((args.light_workers, args.api.port), (1, None));
    assert_eq!(args.api.host, "0.0.0.0");
}

#[test]
fn start_is_the_command_where_none_is_named() {
    for (line, expected) in [
        (&["--port", "8010"][..], &["start", "--port", "8010"][..]),
        (&["serve", "--port", "8010"], &["serve", "--port", "8010"]),
        (&["--help"], &["--help"]),
    ] {
        assert_eq!(
            cli::with_default_command(arguments(line)),
            arguments(expected)
        );
    }
}

#[test]
fn arguments_are_read_as_argparse_reads_them() {
    let Command::Start(args) = parse(&[
        "--port",
        " 8_010 ",
        "--light-w",
        "2",
        "--host",
        "a",
        "--host",
        "b",
        "--forwarded-allow-ips",
        "*",
    ]) else {
        panic!("start");
    };
    assert_eq!(args.api.port, Some(8010));
    assert_eq!(args.light_workers, 2);
    assert_eq!(args.api.host, "b");
    assert_eq!(args.api.forwarded_allow_ips.as_deref(), Some("*"));

    let Command::Serve(args) = parse(&["serve", "--port", "-1"]) else {
        panic!("serve");
    };
    assert_eq!(args.api.port, Some(-1));
}

#[test]
fn arguments_argparse_refuses_exit_with_2() {
    for line in [
        &["--light-workers", "0"][..],
        &["start", "--port", "http"],
        &["start", "--port", "1__0"],
        &["start", "--kind", "light"],
        &["serve", "--light-workers", "1"],
        &["worker"],
        &["worker", "--kind", "medium"],
        &["help"],
        &["provision"],
        &["provision", "lab1", "--device", "other"],
        &[
            "provision",
            "lab1",
            "--device",
            "sim_1q",
            "--twin-of",
            "a.env",
        ],
        &["register", "--token", "qrace_reg_loke.x"],
    ] {
        let error = cli::parse(arguments(line)).expect_err("refused");

        assert_eq!(error.exit_code(), 2, "{line:?}");
    }
    let error = cli::parse(arguments(&["--light-workers", "0"])).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("--light-workers must be at least 1")
    );
}

#[test]
fn provision_gives_the_script_of_the_package_what_it_was_given() {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = folder.path().join("bin/qrace-runner");
    let share = folder.path().join("share/qrace-runner");
    std::fs::create_dir_all(folder.path().join("bin")).unwrap();
    std::fs::create_dir_all(&share).unwrap();
    // Links, as Linux starts no program that is still being written, by a process that another test starts.
    std::fs::hard_link(env!("CARGO_BIN_EXE_qrace-runner"), &program).unwrap();
    let provision = || {
        Process::new(&program)
            .args(["provision", "sim1", "--device", "sim_2q", "--port", "8011"])
            .output()
            .unwrap()
    };

    let refused = provision();
    let script = share.join("provision.sh");
    symlink(PROVISION_SCRIPT, &script).unwrap();
    let provisioned = provision();

    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("install a package"));
    assert_eq!(
        String::from_utf8_lossy(&provisioned.stdout),
        "sim1 --device sim_2q --port 8011\n"
    );
}

#[test]
fn every_command_has_a_page_of_the_manual() {
    let folder = tempfile::tempdir().unwrap();

    let status = Process::new(env!("CARGO_BIN_EXE_qrace-runner"))
        .arg("manual")
        .arg(folder.path())
        .status()
        .unwrap();

    assert!(status.success());
    for page in [
        "qrace-runner",
        "qrace-runner-check-gate-level",
        "qrace-runner-completions",
        "qrace-runner-provision",
        "qrace-runner-register",
        "qrace-runner-serve",
        "qrace-runner-start",
        "qrace-runner-worker",
    ] {
        assert!(folder.path().join(format!("{page}.1")).exists(), "{page}");
    }
}

#[test]
fn every_shell_completes_the_commands() {
    for shell in ["bash", "zsh", "fish"] {
        let output = Process::new(env!("CARGO_BIN_EXE_qrace-runner"))
            .args(["completions", shell])
            .output()
            .unwrap();

        assert!(output.status.success(), "{shell}");
        let script = String::from_utf8(output.stdout).unwrap();
        assert!(script.contains("provision"), "{shell}");
    }
}

#[test]
fn a_command_checks_its_settings_before_it_runs() {
    let folder = tempfile::tempdir().unwrap();
    let env_file = folder.path().join("broken.env");
    std::fs::write(&env_file, "PORT=1\n").unwrap();

    let output = Process::new(env!("CARGO_BIN_EXE_qrace-runner"))
        .args(["serve", "--env-file"])
        .arg(&env_file)
        .env_clear()
        .current_dir(folder.path())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let printed = String::from_utf8_lossy(&output.stderr);
    assert!(
        printed.contains("PORT must be written QRACE_RUNNER_<NAME>"),
        "{printed}"
    );
}

/// Supervision as fast as a test can follow it
fn timing(restart: (f64, f64)) -> Timing {
    Timing {
        check: Duration::from_millis(100),
        health_timeout: Duration::from_millis(300),
        restart_min: Duration::from_secs_f64(restart.0),
        restart_max: Duration::from_secs_f64(restart.1),
    }
}

/// A worker that runs the shell script
fn shell_worker(name: &str, script: String, start_seconds: f64, times: Timing) -> SupervisedWorker {
    let command = move || {
        let mut command = Process::new("sh");
        command.args(["-c", &script]);
        command
    };
    SupervisedWorker::new(name, command, start_seconds, times)
}

/// The lines of the file, none if it is not there
fn lines(file: &std::path::Path) -> usize {
    std::fs::read_to_string(file).map_or(0, |text| text.lines().count())
}

/// Supervises the started workers until `is_done`, or a test's time runs out, and gives
/// what systemd was told
fn supervise_until(
    workers: &mut [SupervisedWorker],
    times: Timing,
    is_done: impl Fn(&[String]) -> bool + Send + 'static,
) -> Vec<String> {
    let should_stop = Arc::new(AtomicBool::new(false));
    let told = Arc::new(Mutex::new(Vec::new()));
    let watcher = {
        let (should_stop, told) = (should_stop.clone(), told.clone());
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(20);
            while !is_done(&told.lock().unwrap()) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            should_stop.store(true, Ordering::SeqCst);
        })
    };
    let notified = told.clone();
    let stopped = supervise(workers, None, times, &should_stop, move |message| {
        notified.lock().unwrap().push(message.to_owned());
    });
    assert_eq!(stopped, None);
    watcher.join().unwrap();
    told.lock().unwrap().clone()
}

#[test]
fn each_device_gets_a_heavy_worker_and_shares_the_light_ones() {
    let folder = tempfile::tempdir().unwrap();
    let env_files: Vec<PathBuf> = ["Alpha", "Beta"]
        .iter()
        .map(|name| {
            let file = folder.path().join(format!("{name}.env"));
            let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
            let text = format!(
                "QRACE_RUNNER_DEFAULT_PREFIX={name}\nQRACE_RUNNER_JWT_SECRET=secret\n\
                 QRACE_RUNNER_PRIVATE_KEY_FILE={fixtures}/private-runner-key.pem\n\
                 QRACE_RUNNER_CLOUD_PUBLIC_KEY_PATH={fixtures}/cloud_public_key.pem\n",
                fixtures = fixtures.display()
            );
            std::fs::write(&file, text).unwrap();
            file
        })
        .collect();
    let context = SettingsContext {
        environment: Default::default(),
        current_dir: folder.path().to_owned(),
        app_root: folder.path().to_owned(),
    };
    let devices = Devices::load(&env_files, &context).unwrap();

    let names: Vec<String> = worker_specs(&devices, 2)
        .into_iter()
        .map(|(name, _)| name)
        .collect();

    assert_eq!(
        names,
        [
            "heavy worker of Alpha",
            "heavy worker of Beta",
            "light worker 1",
            "light worker 2"
        ]
    );
}

#[test]
fn restart_back_off_doubles_up_to_its_most() {
    let seconds = Duration::from_secs;
    let mut back_off = RestartBackOff::new(seconds(1), seconds(5));

    let delays: Vec<_> = (0..5).map(|_| back_off.delay(Duration::ZERO)).collect();

    assert_eq!(delays, [1, 2, 4, 5, 5].map(seconds));
}

#[test]
fn restart_back_off_starts_over_after_a_long_run() {
    let seconds = Duration::from_secs;
    let mut back_off = RestartBackOff::new(seconds(1), seconds(5));
    for _ in 0..3 {
        back_off.delay(Duration::ZERO);
    }

    let delays = (back_off.delay(seconds(5)), back_off.delay(Duration::ZERO));

    assert_eq!(delays, (seconds(1), seconds(2)));
}

#[test]
fn a_stopped_worker_is_restarted_alone_as_the_others_keep_running() {
    let folder = tempfile::tempdir().unwrap();
    let (starts, others) = (folder.path().join("starts"), folder.path().join("others"));
    let times = timing((0.2, 0.4));
    let mut workers = [
        shell_worker(
            "heavy worker of Alpha",
            format!("echo >> {}; exit 1", starts.display()),
            60.0,
            times,
        ),
        shell_worker(
            "heavy worker of Beta",
            format!("echo >> {}; exec sleep 30", others.display()),
            60.0,
            times,
        ),
    ];
    for worker in &mut workers {
        worker.start().unwrap();
    }

    let seen = starts.clone();
    supervise_until(&mut workers, times, move |_| lines(&seen) >= 3);

    assert!(lines(&starts) >= 3);
    assert_eq!(lines(&others), 1);
}

#[test]
fn a_worker_past_its_deadline_is_killed_and_restarted() {
    let folder = tempfile::tempdir().unwrap();
    let starts = folder.path().join("starts");
    let times = timing((0.2, 0.2));
    // reports a deadline over its standard input, then hangs, the first time only
    let script = format!(
        "echo >> {file}; [ $(wc -l < {file}) -eq 1 ] && echo 0.2 >&0; exec sleep 30",
        file = starts.display()
    );
    let mut workers = [shell_worker("heavy worker of Alpha", script, 60.0, times)];
    workers[0].start().unwrap();
    let first = workers[0].pid();

    let seen = starts.clone();
    supervise_until(&mut workers, times, move |_| lines(&seen) >= 2);

    assert_eq!(lines(&starts), 2);
    assert_ne!(workers[0].pid(), first);
}

#[test]
fn a_worker_is_told_its_secret_at_each_start_and_reports_deadlines_after_it() {
    let folder = tempfile::tempdir().unwrap();
    let told = folder.path().join("told");
    let times = timing((0.2, 0.2));
    let script = format!(
        "read -r line; echo \"$line\" >> {}; echo 0.2 >&0; exec sleep 30",
        told.display()
    );
    let worker = shell_worker("heavy worker of Alpha", script, 60.0, times);
    let mut workers = [worker.with_secret("bell".to_owned().into())];
    workers[0].start().unwrap();

    let seen = told.clone();
    supervise_until(&mut workers, times, move |_| lines(&seen) >= 2);

    let told = std::fs::read_to_string(told).unwrap();
    assert!(told.starts_with("bell\nbell\n"), "{told}");
}

#[test]
fn a_secret_is_read_without_what_follows_it() {
    let secret = "a".repeat(64);
    let mut input = Vec::from(format_line(&secret).as_bytes());
    input.extend(b"60\n");
    let mut input = input.as_slice();

    assert_eq!(*read_line(&mut input).unwrap(), secret);
    assert_eq!(input, b"60\n");
    assert!(read_line([b'a'; 1000].as_slice()).is_err());
    assert!(read_line(b"cut off".as_slice()).is_err());
}

#[test]
fn a_worker_stuck_before_its_first_pass_is_killed_at_its_start_up_deadline() {
    let folder = tempfile::tempdir().unwrap();
    let starts = folder.path().join("starts");
    let times = timing((60.0, 60.0));
    let script = format!("echo >> {}; exec sleep 30", starts.display());
    let mut workers = [shell_worker("heavy worker of Alpha", script, 0.5, times)];
    workers[0].start().unwrap();

    let began = Instant::now();
    supervise_until(&mut workers, times, move |_| {
        began.elapsed() > Duration::from_secs(2)
    });

    // killed, and waiting for its back-off
    assert!(!workers[0].is_running());
    assert_eq!(lines(&starts), 1);
}

#[test]
fn an_api_that_stops_answering_its_health_check_is_killed() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // answers once, then accepts and says nothing
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for (index, stream) in listener.incoming().flatten().enumerate() {
            let mut stream = stream;
            if index == 0 {
                let mut request = [0; 512];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
            }
            held.push(stream);
        }
    });
    let times = timing((1.0, 1.0));
    let child = Process::new("sleep").arg("30").spawn().unwrap();
    let health = ApiHealth::new("0.0.0.0", i64::from(port), times.health_timeout);

    let stopped = supervise(
        &mut [],
        Some(ApiProcess { child, health }),
        times,
        &AtomicBool::new(false),
        |_| {},
    );

    // killed, so its code is the signal's negated
    let stopped = stopped.expect("the api stopped");
    assert_eq!((stopped.name, stopped.code), ("api", -9));
}

#[test]
fn systemd_is_told_runner_start_is_alive_while_a_worker_backs_off() {
    let times = timing((60.0, 60.0));
    let mut workers = [shell_worker(
        "heavy worker of Alpha",
        "exit 1".to_owned(),
        60.0,
        times,
    )];
    workers[0].start().unwrap();

    let told = supervise_until(&mut workers, times, |told| told.len() >= 3);

    assert!(told.iter().all(|message| message == "WATCHDOG=1"));
    assert!(!workers[0].is_running());
}

#[test]
fn a_lone_worker_under_a_watchdog_keeps_it_fed_within_its_start_up_deadline() {
    let folder = tempfile::tempdir().unwrap();
    let env_file = folder.path().join("sim.env");
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let text = format!(
        "QRACE_RUNNER_DEFAULT_PREFIX=sim_1q\nQRACE_RUNNER_JWT_SECRET=secret\nQRACE_RUNNER_STORAGE_ROOT={folder}\n\
         QRACE_RUNNER_BOOKING_DB_URL=sqlite:///{folder}/qrace-runner.db\n\
         QRACE_RUNNER_CONFIG={fixtures}/runner_config.simq1.toml\n\
         QRACE_RUNNER_CALIBRATION_SEED={fixtures}/sim_1q.seed.toml\n\
         QRACE_RUNNER_PRIVATE_KEY_FILE={fixtures}/private-runner-key.pem\n\
         QRACE_RUNNER_CLOUD_PUBLIC_KEY_PATH={fixtures}/cloud_public_key.pem\n",
        folder = folder.path().display(),
        fixtures = fixtures.display(),
    );
    std::fs::write(&env_file, text).unwrap();
    let socket = folder.path().join("notify");
    let receiver = UnixDatagram::bind(&socket).unwrap();
    receiver
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();

    let mut worker = Process::new(env!("CARGO_BIN_EXE_qrace-runner"))
        .args(["worker", "--kind", "light", "--env-file"])
        .arg(&env_file)
        .env_clear()
        .env("NOTIFY_SOCKET", &socket)
        .env("WATCHDOG_USEC", "400000")
        .current_dir(folder.path())
        .spawn()
        .unwrap();
    let mut told = Vec::new();
    while told
        .iter()
        .filter(|message| *message == "WATCHDOG=1")
        .count()
        < 3
        || !told.iter().any(|message| message == "READY=1")
    {
        let mut buffer = [0; 64];
        let Ok(length) = receiver.recv(&mut buffer) else {
            break;
        };
        told.push(String::from_utf8_lossy(&buffer[..length]).into_owned());
    }
    terminate(&mut worker);
    let status = worker.wait().unwrap();

    assert!(told.iter().any(|message| message == "READY=1"), "{told:?}");
    assert!(
        told.iter()
            .filter(|message| *message == "WATCHDOG=1")
            .count()
            >= 3
    );
    // SIGTERM ends it after the pass under way
    assert!(status.success(), "{status}");
}
