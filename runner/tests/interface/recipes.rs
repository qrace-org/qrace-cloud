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

//! The recalibration recipes: their routes, their schedules, and a worker running and
//! cancelling them

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use qrace_runner::http::Api;
use qrace_runner::libs::executor::{
    CalibratorError, ElementKind, ElementResult, ExecutorError, NodeProgress, NodeResults,
    NodeStatus, Update,
};
use qrace_runner::services::recalibration;
use serde_json::{Value, json};

use crate::utils::cloud;
use crate::utils::runner::*;
use crate::utils::workers::*;

const BENCHMARK: (&str, &str) = (
    "benchmark_only",
    "label = 'Benchmarking'\nnodes = ['randomized_benchmarking']\ntrigger = 'manual'",
);
const HOURLY: (&str, &str) = (
    "readout_hourly",
    "label = 'Readout, hourly'\nnodes = ['ro_amplitude_two_state_optimization', \
     'resonator_spectroscopy']\ntrigger = 'scheduled'\ninterval = 3600",
);
const DAILY: (&str, &str) = (
    "rabi_daily",
    "label = 'Rabi'\nnodes = ['rabi_oscillations']\ntrigger = 'scheduled'\ninterval = 86400",
);

/// Writes the test device's runner config with the recipes, each a name and its fields
fn write_config(folder: &std::path::Path, recipes: &[(&str, &str)]) -> String {
    let mut config = std::fs::read_to_string(cloud::fixture(DEVICES[0].1)).unwrap();
    for (name, fields) in recipes {
        config.push_str(&format!("\n[recalibration.recipes.{name}]\n{fields}\n"));
    }
    let file = folder.join("runner_config.recipes.toml");
    std::fs::write(&file, config).unwrap();
    file.display().to_string()
}

/// The API of a device with the recipes configured
async fn api_with(recipes: &[(&str, &str)]) -> TestApi {
    TestApi::with(0, |folder| vec![("CONFIG", write_config(folder, recipes))]).await
}

/// Starts the API again, on the recipes in place of those it had
async fn restart_with(api: &TestApi, recipes: &[(&str, &str)]) -> Api {
    write_config(api.folder.path(), recipes);
    Api::start(&api.devices).await.expect("an API")
}

/// An admin's GET, which must succeed
async fn get(api: &TestApi, path: &str) -> Value {
    let response = api.admin("GET", path).await;
    assert_eq!(response.status, 200, "{}", response.json());
    response.json()
}

/// Queues a run of the recipe
async fn run_recipe(api: &TestApi, name: &str) -> Response {
    api.admin("POST", &format!("/recalibration/recipes/{name}/run"))
        .await
}

/// Cancels the recalibration run
async fn cancel(api: &TestApi, run: &Value) -> Response {
    let id = run["id"].as_str().expect("an id");
    api.admin("POST", &format!("/recalibration/runs/{id}/cancel"))
        .await
}

/// The runs of the recipe, the latest due first
async fn runs_of(api: &TestApi, recipe: &str) -> Vec<Value> {
    let runs = get(api, "/recalibration/runs").await;
    let runs = runs.as_array().expect("runs").iter();
    runs.filter(|run| run["recipe"] == recipe)
        .cloned()
        .collect()
}

/// The time of the JSON value
fn time(value: &Value) -> DateTime<Utc> {
    value.as_str().expect("a time").parse().expect("a time")
}

#[tokio::test]
async fn recipes_are_listed_in_name_order_with_their_next_run() {
    let api = api_with(&[HOURLY, BENCHMARK]).await;

    let recipes = get(&api, "/recalibration/recipes").await;

    let next_run_at = recipes[1]["next_run_at"].clone();
    let in_an_hour = Utc::now() + TimeDelta::hours(1);
    assert!((time(&next_run_at) - in_an_hour).num_seconds().abs() < 30);
    let expected = json!([
        {"name": "benchmark_only", "label": "Benchmarking",
         "nodes": ["randomized_benchmarking"], "trigger": "manual", "interval": null,
         "next_run_at": null},
        {"name": "readout_hourly", "label": "Readout, hourly",
         "nodes": ["ro_amplitude_two_state_optimization", "resonator_spectroscopy"],
         "trigger": "scheduled", "interval": 3600, "next_run_at": next_run_at}
    ]);
    assert_eq!(recipes, expected);
}

#[tokio::test]
async fn recipe_routes_are_for_cloud_admins_alone() {
    let api = api_with(&[BENCHMARK]).await;
    let user = api.new_user().await;

    for (method, path) in [
        ("GET", "/recalibration/recipes"),
        ("POST", "/recalibration/recipes/benchmark_only/run"),
        ("GET", "/recalibration/runs"),
        ("GET", "/recalibration/runs/some-id/nodes"),
        ("GET", "/recalibration/runs/some-id/nodes/0/results"),
        ("POST", "/recalibration/runs/unknown/cancel"),
        ("GET", "/system_test/recalibration/runs"),
    ] {
        let response = api.cloud(method, path, &cloud_user(&user)).await;

        let expected = (403, json!({"detail": "Forbidden"}));
        assert_eq!(response.both(), expected, "{path}");
        assert_eq!(api.anonymous(method, path).await.status, 401, "{path}");
    }
}

#[tokio::test]
async fn running_a_recipe_by_hand_queues_one_run_of_it() {
    let api = api_with(&[BENCHMARK]).await;

    let response = run_recipe(&api, "benchmark_only").await;
    let again = run_recipe(&api, "benchmark_only").await;
    let unknown = run_recipe(&api, "gone").await;

    assert_eq!(response.status, 200, "{}", response.json());
    let run = response.json();
    let expected = json!({
        "id": run["id"], "recipe": "benchmark_only", "status": "scheduled",
        "due_at": run["due_at"], "started_at": null, "ended_at": null, "interval": null,
        "error": null, "is_cancel_requested": false
    });
    assert_eq!(run, expected);
    assert!(time(&run["due_at"]) <= Utc::now());
    assert_eq!(again.status, 409, "{}", again.json());
    let expected = (404, json!({"detail": "recipe 'gone' is not configured"}));
    assert_eq!(unknown.both(), expected);
    assert_eq!(runs_of(&api, "benchmark_only").await, [run]);
}

#[tokio::test]
async fn a_recipe_is_not_run_while_the_device_is_offline() {
    let api = api_with(&[BENCHMARK]).await;
    api.switch_off().await;

    let response = run_recipe(&api, "benchmark_only").await;

    let expected = (503, json!({"detail": "system_test is offline"}));
    assert_eq!(response.both(), expected);
    assert!(runs_of(&api, "benchmark_only").await.is_empty());
}

#[tokio::test]
async fn runs_list_full_recalibrations_and_recipes_latest_due_first() {
    let api = api_with(&[HOURLY, BENCHMARK]).await;
    run_recipe(&api, "benchmark_only").await;

    let runs = get(&api, "/recalibration/runs").await;

    let recipes: Vec<&Value> = runs
        .as_array()
        .unwrap()
        .iter()
        .map(|run| &run["recipe"])
        .collect();
    // due in an hour, now, and ten seconds after the start
    assert_eq!(
        recipes,
        [
            &json!("readout_hourly"),
            &Value::Null,
            &json!("benchmark_only")
        ]
    );
}

#[tokio::test]
async fn init_and_cancel_leave_recipes_schedules_alone() {
    let api = api_with(&[HOURLY]).await;
    let before = runs_of(&api, "readout_hourly").await;

    api.admin("POST", "/recalibration/init?interval=4").await;
    api.admin("POST", "/recalibration/cancel").await;

    assert_eq!(runs_of(&api, "readout_hourly").await, before);
    let next = recalibration::next(&api.db, &api.device).await;
    assert!(next.expect("a query").is_none());
}

#[tokio::test]
async fn a_scheduled_run_is_cancelled_once() {
    let api = api_with(&[HOURLY]).await;
    let scheduled = runs_of(&api, "readout_hourly").await.remove(0);

    let cancelled = cancel(&api, &scheduled).await;
    let again = cancel(&api, &scheduled).await;
    let unknown = cancel(&api, &json!({"id": "unknown"})).await;

    assert_eq!(cancelled.status, 200, "{}", cancelled.json());
    assert_eq!(cancelled.json()["status"], "cancelled");
    assert!(cancelled.json()["ended_at"].is_string());
    assert_eq!(again.status, 409, "{}", again.json());
    assert_eq!(unknown.status, 404, "{}", unknown.json());
    let recipes = get(&api, "/recalibration/recipes").await;
    assert_eq!(recipes[0]["next_run_at"], Value::Null);
}

#[tokio::test]
async fn another_devices_run_is_not_found() {
    let api = api_with(&[]).await;
    recalibration::schedule(&api.db, "another", "theirs", Utc::now(), None)
        .await
        .unwrap();

    let response = cancel(&api, &json!({"id": "theirs"})).await;

    assert_eq!(response.status, 404, "{}", response.json());
}

#[tokio::test]
async fn a_start_drops_the_schedules_of_removed_recipes_and_adds_new_ones() {
    let api = api_with(&[HOURLY]).await;

    let _restarted = restart_with(&api, &[DAILY]).await;

    assert!(runs_of(&api, "readout_hourly").await.is_empty());
    let [added] = &runs_of(&api, "rabi_daily").await[..] else {
        panic!("one run");
    };
    assert_eq!(added["interval"], 86400.0);
    let in_a_day = Utc::now() + TimeDelta::days(1);
    assert!((time(&added["due_at"]) - in_a_day).num_seconds().abs() < 30);
}

#[tokio::test]
async fn a_start_keeps_a_schedule_of_the_same_interval_and_moves_a_changed_one() {
    let api = api_with(&[HOURLY]).await;
    let first = runs_of(&api, "readout_hourly").await.remove(0);

    let _same = restart_with(&api, &[HOURLY]).await;
    let kept = runs_of(&api, "readout_hourly").await;
    assert_eq!(kept, std::slice::from_ref(&first));

    let minutely = (HOURLY.0, &*HOURLY.1.replace("3600", "60"));
    let _sooner = restart_with(&api, &[minutely]).await;
    let [sooner] = &runs_of(&api, "readout_hourly").await[..] else {
        panic!("one run");
    };
    assert_eq!(
        (&sooner["id"], &sooner["interval"]),
        (&first["id"], &json!(60.0))
    );
    assert!(time(&sooner["due_at"]) <= Utc::now() + TimeDelta::seconds(60));

    // a longer interval does not put off the run that is due
    let _later = restart_with(&api, &[HOURLY]).await;
    let [later] = &runs_of(&api, "readout_hourly").await[..] else {
        panic!("one run");
    };
    assert_eq!(later["interval"], 3600.0);
    assert_eq!(later["due_at"], sooner["due_at"]);
}

#[tokio::test]
async fn a_start_keeps_a_run_queued_by_hand_of_a_recipe_made_manual() {
    let api = api_with(&[HOURLY]).await;
    let queued = run_recipe(&api, "readout_hourly").await.json();

    let manual = (HOURLY.0, "label = 'x'\nnodes = ['t1']\ntrigger = 'manual'");
    let _restarted = restart_with(&api, &[manual]).await;

    assert_eq!(runs_of(&api, "readout_hourly").await, [queued]);
}

#[tokio::test]
async fn a_start_stops_a_run_under_way_of_a_removed_recipe_from_repeating() {
    let api = api_with(&[HOURLY]).await;
    let later = Utc::now() + TimeDelta::hours(2);
    let claimed = recalibration::claim_due(&api.db, &api.device, "next", later, None, &[HOURLY.0])
        .await
        .unwrap();
    // the full recalibration is due first
    assert_eq!(claimed.expect("one due").recipe, None);
    let claimed = recalibration::claim_due(&api.db, &api.device, "after", later, None, &[HOURLY.0])
        .await
        .unwrap()
        .expect("one due");

    let _restarted = restart_with(&api, &[]).await;

    let [under_way] = &runs_of(&api, "readout_hourly").await[..] else {
        panic!("only the run under way");
    };
    assert_eq!(under_way["id"], claimed.id.as_str());
    assert_eq!(under_way["interval"], Value::Null);
}

#[tokio::test]
async fn a_start_refuses_a_recipe_of_an_unknown_node() {
    let api = api_with(&[]).await;
    let wrong = ("wrong", "label = 'x'\nnodes = ['t3']\ntrigger = 'manual'");
    write_config(api.folder.path(), &[wrong]);

    let error = Api::start(&api.devices).await.err().expect("a refusal");

    let message = error.to_string();
    assert!(
        message.contains("recalibration.recipes.wrong.nodes.0"),
        "{message}"
    );
}

/// A worker whose calibrator is the fake, noting the nodes of each run it is given
async fn worker_noting_nodes(api: &TestApi) -> (TestWorker, Arc<Mutex<Vec<Vec<String>>>>) {
    let worker = TestWorker::start(api).await;
    let given = Arc::new(Mutex::new(Vec::new()));
    let noted = given.clone();
    worker.hook(|hooks| {
        hooks.calibrator = Some(Arc::new(move |nodes, _, _| {
            noted
                .lock()
                .unwrap()
                .push(nodes.unwrap_or_default().to_vec());
            Ok(Some(fake_calibration()))
        }));
    });
    (worker, given)
}

/// How many recalibrated events the cloud was sent
fn recalibrated(api: &TestApi) -> usize {
    let events = api.cloud.sent_events();
    let recalibrations = events
        .iter()
        .filter(|event| event["name"] == "recalibrated");
    recalibrations.count()
}

/// The device's calibration seed file
fn seed(api: &TestApi) -> String {
    std::fs::read_to_string(api.folder.path().join(DEVICES[0].2)).unwrap()
}

#[tokio::test]
async fn a_worker_runs_a_recipes_nodes_in_order_and_saves_what_it_found() {
    let api = api_with(&[HOURLY]).await;
    let (mut worker, given) = worker_noting_nodes(&api).await;
    run_recipe(&api, "readout_hourly").await;
    let events = recalibrated(&api);

    worker.run_one().await;

    let nodes = [
        "ro_amplitude_two_state_optimization",
        "resonator_spectroscopy",
    ];
    assert_eq!(*given.lock().unwrap(), [nodes]);
    let runs = runs_of(&api, "readout_hourly").await;
    let statuses: Vec<&Value> = runs.iter().map(|run| &run["status"]).collect();
    // the scheduled one stays, and the run by hand repeats nothing
    assert_eq!(statuses, ["scheduled", "finished"]);
    assert_eq!(recalibrated(&api), events + 1);
}

#[tokio::test]
async fn a_scheduled_recipes_run_schedules_its_next() {
    let due_at_once = (
        "often",
        "label = 'x'\nnodes = ['t1']\ntrigger = 'scheduled'\ninterval = 1",
    );
    let api = api_with(&[due_at_once]).await;
    let (mut worker, _) = worker_noting_nodes(&api).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;

    worker.run_one().await;

    let runs = runs_of(&api, "often").await;
    let [next, ran] = &runs[..] else {
        panic!("two runs: {runs:?}");
    };
    assert_eq!(
        (&next["status"], &ran["status"]),
        (&json!("scheduled"), &json!("finished"))
    );
    assert_eq!(next["interval"], 1.0);
}

#[tokio::test]
async fn a_recipe_the_worker_does_not_know_fails_and_is_not_repeated() {
    let api = api_with(&[]).await;
    let (mut worker, _) = worker_noting_nodes(&api).await;
    // as an API restarted on a newer config than the worker's would
    recalibration::queue_run(&api.db, &api.device, "new", "newer", Utc::now())
        .await
        .unwrap();

    worker.run_one().await;

    let [failed] = &runs_of(&api, "newer").await[..] else {
        panic!("one run");
    };
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["error"], "recipe 'newer' is not configured");
}

/// Cancels the run under way once the calibrator starts, from a thread of its own, as the
/// API's process would
async fn cancel_under_way(api: &TestApi, id: &str) -> Response {
    for _ in 0..200 {
        let runs = get(api, "/recalibration/runs").await;
        let is_started = |run: &Value| run["id"] == id && run["status"] == "started";
        if runs.as_array().unwrap().iter().any(is_started) {
            return cancel(api, &json!({"id": id})).await;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the run did not start");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_under_way_is_stopped_between_nodes_and_nothing_of_it_saved() {
    let api = api_with(&[HOURLY]).await;
    let mut worker = TestWorker::start(&api).await;
    let ran = Arc::new(Mutex::new(0));
    let counted = ran.clone();
    worker.hook(|hooks| {
        hooks.calibrator = Some(Arc::new(move |nodes, cancellation, _| {
            // each node takes long, and the run stops before the next one once asked to
            for _ in nodes.unwrap_or_default() {
                if cancellation.is_requested() {
                    return Err(ExecutorError::from(CalibratorError::Cancelled));
                }
                *counted.lock().unwrap() += 1;
                for _ in 0..100 {
                    if cancellation.is_requested() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            Ok(Some(fake_calibration()))
        }));
    });
    let id = run_recipe(&api, "readout_hourly").await.json()["id"].clone();
    let id = id.as_str().unwrap();
    let (events, seed_before) = (recalibrated(&api), seed(&api));

    let cancel_in_first_node = async {
        // the run is marked started a moment before its first node is
        while *ran.lock().unwrap() == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        cancel_under_way(&api, id).await
    };
    let cancel_in_time = tokio::time::timeout(Duration::from_secs(20), cancel_in_first_node);

    let ((), response) = tokio::join!(worker.run_one(), cancel_in_time);
    let response = response.expect("a first node");

    assert_eq!(response.status, 200, "{}", response.json());
    assert_eq!(response.json()["status"], "started");
    assert_eq!(response.json()["is_cancel_requested"], true);
    assert_eq!(*ran.lock().unwrap(), 1);
    let runs = runs_of(&api, "readout_hourly").await;
    let cancelled = runs.iter().find(|run| run["id"] == id).unwrap();
    assert_eq!(cancelled["status"], "cancelled");
    assert_eq!(cancelled["error"], "cancelled by an admin");
    assert_eq!((recalibrated(&api), seed(&api)), (events, seed_before));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_tells_how_each_of_its_nodes_goes_until_it_is_cancelled() {
    let api = api_with(&[BENCHMARK]).await;
    let mut worker = TestWorker::start(&api).await;
    worker.hook(|hooks| {
        hooks.calibrator = Some(Arc::new(|_, cancellation, on_progress| {
            on_progress(Update {
                nodes: vec![
                    get_node("t1", NodeStatus::Finished),
                    get_node("rabi_oscillations", NodeStatus::Started),
                    get_node("randomized_benchmarking", NodeStatus::Scheduled),
                ],
                found: Some(NodeResults {
                    place: 0,
                    results: vec![get_failure("q2")],
                }),
            });
            while !cancellation.is_requested() {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(ExecutorError::from(CalibratorError::Cancelled))
        }));
    });
    let run = run_recipe(&api, "benchmark_only").await.json();
    let path = format!("/recalibration/runs/{}/nodes", run["id"].as_str().unwrap());

    let cancel_after_progress = async {
        loop {
            let nodes = get(&api, &path).await;
            if nodes != json!([]) {
                cancel(&api, &run).await;
                return nodes;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let in_time = tokio::time::timeout(Duration::from_secs(20), cancel_after_progress);
    let ((), running) = tokio::join!(worker.run_one(), in_time);

    let running = running.expect("its nodes");
    let node = json!({
        "name": "t1", "status": "finished", "element": "qubit", "depends_on": [], "stores": ["t1_time"],
        "elements": ["q1", "q2"], "failed": ["q2"],
        "started_at": "2027-01-01T10:00:00Z", "ended_at": null,
    });
    assert_eq!(running[0], node);
    let cancelled = get(&api, &path).await;
    let found = get(&api, &format!("{path}/0/results")).await;
    let failure =
        json!([{"element": "q2", "error": "no decay", "values": [], "sweep": null, "shots": null}]);
    assert_eq!(found, failure);
    assert_eq!(get(&api, &format!("{path}/1/results")).await, json!([]));
    let missing = api.admin("GET", &format!("{path}/3/results")).await;
    assert_eq!(missing.status, 404);
    assert_eq!(
        list_statuses(&running),
        ["finished", "started", "scheduled"]
    );
    assert_eq!(
        list_statuses(&cancelled),
        ["finished", "cancelled", "skipped"]
    );
}

/// A node that has two qubits, of which one fails
fn get_node(name: &str, status: NodeStatus) -> NodeProgress {
    NodeProgress {
        name: name.to_owned(),
        status,
        element: ElementKind::Qubit,
        depends_on: Vec::new(),
        stores: vec!["t1_time".to_owned()],
        elements: vec!["q1".to_owned(), "q2".to_owned()],
        failed: vec!["q2".to_owned()],
        started_at: Some("2027-01-01T10:00:00Z".parse().unwrap()),
        ended_at: None,
    }
}

/// What a node found of a qubit that it did not calibrate
fn get_failure(qubit: &str) -> ElementResult {
    ElementResult {
        element: qubit.to_owned(),
        error: Some("no decay".to_owned()),
        values: Vec::new(),
        sweep: None,
        shots: None,
    }
}

/// The statuses of nodes, in order
fn list_statuses(nodes: &Value) -> Vec<&Value> {
    let nodes = nodes.as_array().expect("nodes").iter();
    nodes.map(|node| &node["status"]).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_cancelled_as_it_finishes_saves_nothing_and_keeps_its_schedule() {
    let often = (
        "often",
        "label = 'x'\nnodes = ['t1']\ntrigger = 'scheduled'\ninterval = 1",
    );
    let api = api_with(&[often]).await;
    let mut worker = TestWorker::start(&api).await;
    let db = api.db.clone();
    let device = api.device.clone();
    let runtime = tokio::runtime::Handle::current();
    let scheduled = runs_of(&api, "often").await.remove(0);
    let id = scheduled["id"].as_str().unwrap().to_owned();
    worker.hook(|hooks| {
        // the request arrives too late for the calibrator to notice it
        hooks.calibrator = Some(Arc::new(move |_, _, _| {
            runtime
                .block_on(recalibration::cancel(&db, &device, &id, Utc::now()))
                .expect("a cancellation");
            Ok(Some(fake_calibration()))
        }));
    });
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let (events, seed_before) = (recalibrated(&api), seed(&api));

    worker.run_one().await;

    let runs = runs_of(&api, "often").await;
    let statuses: Vec<&Value> = runs.iter().map(|run| &run["status"]).collect();
    assert_eq!(statuses, ["scheduled", "cancelled"]);
    assert_eq!((recalibrated(&api), seed(&api)), (events, seed_before));
}

#[tokio::test]
async fn expiry_keeps_the_last_ended_run_of_each_recipe() {
    let api = api_with(&[BENCHMARK, HOURLY]).await;
    let (mut worker, _) = worker_noting_nodes(&api).await;
    api.admin("POST", "/recalibration/cancel").await;
    for name in ["benchmark_only", "readout_hourly", "benchmark_only"] {
        run_recipe(&api, name).await;
        worker.run_one().await;
    }
    api.admin("POST", "/recalibration/init").await;
    worker.run_one().await;
    let last_benchmark = runs_of(&api, "benchmark_only").await.remove(0);

    worker.set(|settings| settings.recalibrations_ttl = 0.001);
    tokio::time::sleep(Duration::from_millis(20)).await;
    worker.run().await;

    let runs = get(&api, "/recalibration/runs").await;
    let mut ended: Vec<String> = runs
        .as_array()
        .unwrap()
        .iter()
        .filter(|run| run["status"] == "finished")
        .map(|run| run["recipe"].as_str().unwrap_or("full").to_owned())
        .collect();
    ended.sort();
    assert_eq!(ended, ["benchmark_only", "full", "readout_hourly"]);
    assert_eq!(runs_of(&api, "benchmark_only").await, [last_benchmark]);
}
