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

//! Runs a test's jobs with the dispatcher, on an executor whose stages a test can watch, fail
//! or make take their jobs' test_duration

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, TimeDelta, Utc};
use qrace_runner::cli::worker::{Dispatcher, load};
use qrace_runner::libs::circuits::{CircuitJobParams, CircuitPool};
use qrace_runner::libs::config;
use qrace_runner::libs::config::device_parameters::{DeviceCalibration, RunnerConfig};
use qrace_runner::libs::crypto::JobKey;
use qrace_runner::libs::db::Db;
use qrace_runner::libs::executor::{
    Cancellation, Executor, ExecutorError, SharedExecutor, Update, share,
};
use qrace_runner::libs::scheduler::{RunOutcome, Scheduler};
use qrace_runner::services::bookings::Booking;
use qrace_runner::services::devices::DeviceResources;
use qrace_runner::services::jobs;
use qrace_runner::services::jobs::Job;

use crate::utils::cloud::fixture;
use crate::utils::runner::*;

/// how many seconds before a booking it is made
pub const AHEAD: i64 = 60;

/// How long a booker leaves their booking unused before others' jobs run in it, in seconds:
/// longer than a busy machine takes over a test
pub const MAX_IDLE: i64 = 60;

/// Called with a job's ID as a stage of it begins or ends; an error fails the stage
pub type Hook = Arc<dyn Fn(&str) -> Result<(), ExecutorError> + Send + Sync>;

/// What a test makes the executor do around its steps
#[derive(Default, Clone)]
pub struct Hooks {
    pub before_preprocess: Option<Hook>,
    pub after_preprocess: Option<Hook>,
    pub before_run: Option<Hook>,
    pub after_run: Option<Hook>,
    /// what the recalibration finds, or fails with, in place of the calibrator
    pub calibrator: Option<Calibrate>,
}

/// Runs the hook, if there is one
fn call(hook: &Option<Hook>, job_id: &str) -> Result<(), ExecutorError> {
    hook.as_ref().map_or(Ok(()), |hook| hook(job_id))
}

/// Stands in for the calibrator: given the nodes of the recipe run, none for the full
/// recalibration, what asks it to stop, and what to tell how the nodes go
pub type Calibrate = Arc<
    dyn Fn(
            Option<&[String]>,
            &Cancellation,
            &mut dyn FnMut(Update),
        ) -> Result<Option<DeviceCalibration>, ExecutorError>
        + Send
        + Sync,
>;

/// Finds the calibration of expected_recalibration.seed.toml, as the Python tests' fake
/// calibrator does
pub fn fake_calibration() -> DeviceCalibration {
    let config = RunnerConfig::from_toml(
        &fixture("runner_config.toml"),
        &fixture("expected_recalibration.seed.toml"),
    )
    .expect("a runner config");
    DeviceCalibration::from_config(&config).expect("a calibration")
}

/// An error that is none of the runner's own, as a lost device's
pub fn unexpected() -> ExecutorError {
    ExecutorError::Io {
        file: PathBuf::from("device"),
        error: std::io::Error::other("lost"),
    }
}

/// Passes time without waiting for it: the bookings, and what the jobs last did, move into the
/// past in the database
#[derive(Clone)]
pub struct Clock {
    db: Db,
    passed: Arc<Mutex<TimeDelta>>,
    /// when each job's execution started, by this clock
    starts: Arc<Mutex<HashMap<String, DateTime<Utc>>>>,
}

impl Clock {
    /// A clock that no time has passed on yet
    fn new(db: &Db) -> Self {
        Self {
            db: db.clone(),
            passed: Arc::default(),
            starts: Arc::default(),
        }
    }

    /// The time, with all that was passed
    fn now(&self) -> DateTime<Utc> {
        Utc::now() + *self.passed.lock().unwrap()
    }

    /// Lets the time pass
    pub async fn pass(&self, span: TimeDelta) {
        let columns = [
            ("booking", "id", "start_utc"),
            ("booking", "id", "end_utc"),
            ("job", "job_id", "updated_at"),
            ("job", "job_id", "executed_at"),
        ];
        for (table, key, column) in columns {
            let sql = format!("SELECT {key}, {column} FROM {table}");
            for row in self.db.fetch(&sql, &[]).await.expect("the rows") {
                let id = row.text(0).expect("an id");
                let time = row.opt_time(1).expect("a time").map(|time| time - span);
                let sql = format!("UPDATE {table} SET {column} = $1 WHERE {key} = $2");
                let values = [time.into(), (&id).into()];
                self.db.execute(&sql, &values).await.expect("an update");
            }
        }
        *self.passed.lock().unwrap() += span;
    }
}

/// The device's own executor, with the hooks around its stages, its jobs taking the
/// test_duration in their first circuit's metadata
struct Watched {
    inner: SharedExecutor,
    hooks: Arc<Mutex<Hooks>>,
    durations: Mutex<HashMap<String, f64>>,
    clock: Clock,
    runtime: tokio::runtime::Handle,
}

impl Watched {
    /// The hooks as they are now
    fn hooks(&self) -> Hooks {
        self.hooks.lock().unwrap().clone()
    }
}

impl Executor for Watched {
    fn runner_config(&self) -> Arc<RunnerConfig> {
        self.inner.lock().unwrap().runner_config()
    }

    fn create_experiment_folder(&self) -> Result<(String, PathBuf), ExecutorError> {
        self.inner.lock().unwrap().create_experiment_folder()
    }

    fn preprocess(
        &self,
        params: &CircuitJobParams,
        job_id: &str,
        results_folder: &Path,
        tuid: String,
        key: Option<&JobKey>,
    ) -> Result<f64, ExecutorError> {
        call(&self.hooks().before_preprocess, job_id)?;
        let mut duration =
            self.inner
                .lock()
                .unwrap()
                .preprocess(params, job_id, results_folder, tuid, key)?;
        let wanted = params.circuits[0].metadata.get("test_duration");
        if let Some(wanted) = wanted.and_then(serde_json::Value::as_f64) {
            duration = wanted;
            let mut durations = self.durations.lock().unwrap();
            durations.insert(job_id.to_owned(), wanted);
        }
        call(&self.hooks().after_preprocess, job_id)?;
        Ok(duration)
    }

    fn run(
        &self,
        job_id: &str,
        inputs_folder: &Path,
        cancellation: &Cancellation,
        key: Option<&JobKey>,
    ) -> Result<PathBuf, ExecutorError> {
        call(&self.hooks().before_run, job_id)?;
        let started = Instant::now();
        let now = self.clock.now();
        let mut starts = self.clock.starts.lock().unwrap();
        starts.insert(job_id.to_owned(), now);
        drop(starts);
        let inner = self.inner.lock().unwrap();
        let results = inner.run(job_id, inputs_folder, cancellation, key)?;
        drop(inner);
        let wanted = self.durations.lock().unwrap().get(job_id).copied();
        if let Some(wanted) = wanted {
            let left = Duration::from_secs_f64(wanted).saturating_sub(started.elapsed());
            let left = TimeDelta::from_std(left).expect("a short time");
            self.runtime.block_on(self.clock.pass(left));
        }
        call(&self.hooks().after_run, job_id)?;
        Ok(results)
    }

    fn recalibrate(
        &mut self,
        recipe_nodes: Option<&[String]>,
        cancellation: &Cancellation,
        on_progress: &mut dyn FnMut(Update),
    ) -> Result<Option<DeviceCalibration>, ExecutorError> {
        let Some(calibrate) = self.hooks().calibrator else {
            let mut inner = self.inner.lock().unwrap();
            return inner.recalibrate(recipe_nodes, cancellation, on_progress);
        };
        calibrate(recipe_nodes, cancellation, on_progress)
    }

    fn keep_calibration(&mut self, calibration: &DeviceCalibration) -> Result<(), ExecutorError> {
        self.inner.lock().unwrap().keep_calibration(calibration)
    }

    fn add_pulse_calibration(
        &self,
        calibration: DeviceCalibration,
    ) -> Result<DeviceCalibration, ExecutorError> {
        self.inner
            .lock()
            .unwrap()
            .add_pulse_calibration(calibration)
    }
}

/// A dispatcher of the API's device, running its heavy and light work
pub struct TestWorker {
    pub dispatcher: Dispatcher,
    pub scheduler: Scheduler,
    pub hooks: Arc<Mutex<Hooks>>,
    pub clock: Clock,
}

/// Loads what the heavy worker of the device runs with, its executor watched
pub async fn resources(api: &TestApi, pool: &CircuitPool) -> (DeviceResources, Arc<Mutex<Hooks>>) {
    resources_on(api, pool, &Clock::new(&api.db)).await
}

/// Loads what the heavy worker of the device runs with, its jobs taking their time on the clock
async fn resources_on(
    api: &TestApi,
    pool: &CircuitPool,
    clock: &Clock,
) -> (DeviceResources, Arc<Mutex<Hooks>>) {
    let settings = api.devices.default_device();
    let mut device = load(settings, true, pool)
        .await
        .expect("the device's resources");
    let hooks = Arc::new(Mutex::new(Hooks::default()));
    device.executor = device.executor.map(|inner| {
        share(Watched {
            inner,
            hooks: hooks.clone(),
            durations: Mutex::default(),
            clock: clock.clone(),
            runtime: tokio::runtime::Handle::current(),
        })
    });
    (device, hooks)
}

/// A dispatcher of all the work of the device, which runs it though switched off
pub fn dispatcher_of(device: DeviceResources, pool: CircuitPool) -> Dispatcher {
    let mut dispatcher = Dispatcher::new(vec![device], true, true, pool);
    dispatcher.should_wait_while_offline = false;
    dispatcher
}

impl TestWorker {
    /// A worker of the API's device, on the dummy executor
    pub async fn start(api: &TestApi) -> Self {
        let pool = CircuitPool::new(1).expect("a circuit thread");
        let clock = Clock::new(&api.db);
        let (mut device, hooks) = resources_on(api, &pool, &clock).await;
        device.settings.max_idle_time = MAX_IDLE;
        Self {
            dispatcher: dispatcher_of(device, pool),
            scheduler: Scheduler::default(),
            hooks,
            clock,
        }
    }

    /// Lets the seconds pass without waiting for them
    pub async fn pass(&self, seconds: i64) {
        self.clock.pass(TimeDelta::seconds(seconds)).await;
    }

    /// Books the device for the user for the seconds, and passes the time until the booking
    /// starts: one to start now would be refused if the request took long
    pub async fn start_booking(&self, api: &TestApi, user_id: &str, seconds: f64) {
        let response = api.book(user_id, AHEAD as f64, seconds).await;
        assert_eq!(response.status, 200, "{}", response.json());
        self.pass(AHEAD).await;
    }

    /// Books the device as [`TestWorker::start_booking`] does, for the user's project
    pub async fn start_booking_for(&self, api: &TestApi, holder: (&str, &str), seconds: f64) {
        let response = api.book_for(holder, AHEAD as f64, seconds).await;
        assert_eq!(response.status, 200, "{}", response.json());
        self.pass(AHEAD).await;
    }

    /// The device's bookings, with their times by the worker's clock, as `started_at` gives them
    pub async fn bookings(&self, api: &TestApi) -> Vec<Booking> {
        let mut bookings = api.stored_bookings().await;
        let passed = *self.clock.passed.lock().unwrap();
        for booking in &mut bookings {
            booking.start_utc += passed;
            booking.end_utc += passed;
        }
        bookings
    }

    /// When the job's execution started, by the worker's clock
    pub fn started_at(&self, job_id: &str) -> DateTime<Utc> {
        self.clock.starts.lock().unwrap()[job_id]
    }

    /// The worker's device
    pub fn device(&self) -> DeviceResources {
        self.dispatcher.devices[0].clone()
    }

    /// Changes the settings of the device
    pub fn set(&mut self, change: impl FnOnce(&mut config::DeviceSettings)) {
        change(&mut self.dispatcher.devices[0].settings);
    }

    /// Changes what the executor does around its steps
    pub fn hook(&self, change: impl FnOnce(&mut Hooks)) {
        change(&mut self.hooks.lock().unwrap());
    }

    /// Runs what is due until nothing is
    pub async fn run(&mut self) -> RunOutcome {
        self.scheduler
            .run(&mut self.dispatcher, true, None)
            .await
            .expect("a pass")
    }

    /// Runs one stage
    pub async fn run_one(&mut self) {
        let outcome = self
            .scheduler
            .run(&mut self.dispatcher, true, Some(1))
            .await
            .expect("a pass");
        assert!(outcome.has_run, "nothing was due");
    }

    /// Runs the worker until nothing is due and no booking or recalibration it waits for
    /// is to come, passing the time until then
    pub async fn run_until_done(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while Instant::now() < deadline {
            self.run().await;
            let device = self.device();
            let jobs = jobs::store_of(&device);
            let next = jobs::upkeep::next_change_at(&device)
                .await
                .expect("a query");
            let Some(next) = next else {
                return;
            };
            if !has_waiting(&jobs).await {
                return;
            }
            let wait = (next - Utc::now()).max(TimeDelta::zero());
            self.clock.pass(wait + TimeDelta::milliseconds(20)).await;
        }
        panic!("the worker took too long");
    }
}

/// Whether a job is still pending
async fn has_waiting(jobs: &jobs::JobsStore) -> bool {
    stored_jobs(jobs)
        .await
        .iter()
        .any(|job| job.status == jobs::JobStatus::Pending)
}

/// Every job of the device
pub async fn stored_jobs(jobs: &jobs::JobsStore) -> Vec<Job> {
    jobs.find(None, None, 0, None).await.expect("the jobs")
}

/// A job file whose job takes the seconds, on the worker's clock
pub fn timed_job(job_id: &str, duration: f64) -> String {
    let mut x = circuit("x", "x $0;\nc[0] = measure $0;", 1);
    x["metadata"] = serde_json::json!({"test_duration": duration});
    serde_json::json!({"job_id": job_id, "params": {"circuits": [x], "shots": 10}}).to_string()
}

/// Uploads a job of the user that takes the seconds, giving its ID
pub async fn submit_timed(api: &TestApi, user: &str, duration: f64) -> String {
    submit_timed_for(api, user, serde_json::Value::Null, duration).await
}

/// Uploads a job as [`submit_timed`] does, for a project, unless this is null
pub async fn submit_timed_for(
    api: &TestApi,
    user: &str,
    project: serde_json::Value,
    duration: f64,
) -> String {
    let job_id = uuid4();
    let token = api.token_for(user, &job_id, project).await;
    let response = api.upload(&token, &timed_job(&job_id, duration), "").await;
    assert_eq!(response.status, 200, "{}", response.json());
    job_id
}

/// The job_updated events sent to the cloud, in order
pub fn job_updates(api: &TestApi) -> Vec<serde_json::Value> {
    api.cloud
        .sent_events()
        .into_iter()
        .filter(|event| event["name"] == "job_updated")
        .map(|event| event["data"].clone())
        .collect()
}

/// Leaves the job at the stage, claimed a day ago by a worker that has since died
pub async fn claim_long_ago(api: &TestApi, job_id: &str, stage: jobs::Stage) {
    jobs::stages::update_job_stage(&api.jobs(), job_id, stage)
        .await
        .expect("a stage");
    set_time_back(api, "claimed_at", job_id, chrono::TimeDelta::days(1)).await;
}

/// Leaves the job as if it was last written so many seconds ago
pub async fn set_updated_long_ago(api: &TestApi, job_id: &str, seconds: i64) {
    let ago = chrono::TimeDelta::seconds(seconds);
    set_time_back(api, "updated_at", job_id, ago).await;
}

/// Writes the time that long ago into the job's column
async fn set_time_back(api: &TestApi, column: &str, job_id: &str, ago: chrono::TimeDelta) {
    let file = api.folder.path().join("booking.db");
    let pool = sqlx::SqlitePool::connect(&format!("sqlite://{}", file.display()))
        .await
        .expect("a database");
    let then = (Utc::now() - ago)
        .format("%Y-%m-%d %H:%M:%S%.6f")
        .to_string();
    let sql = match column {
        "claimed_at" => "UPDATE job SET claimed_at = ? WHERE job_id = ?",
        _ => "UPDATE job SET updated_at = ? WHERE job_id = ?",
    };
    sqlx::query(sql)
        .bind(then)
        .bind(job_id)
        .execute(&pool)
        .await
        .expect("an update");
    pool.close().await;
}
