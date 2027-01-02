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

//! What is not there for those who may not see it, on every route.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::utils::browser::{Browser, SharedCloud};
use crate::utils::cloud::Answer;
use crate::utils::runner::{Socket, describe_device};

const POST: Method = Method::POST;
/// A word in all that Ada makes and measures, and in nothing else.
const SECRET: &str = "bartimaeus";
/// What an administrator may ask of what is another's, in an order in which each is still there. All else is refused.
const FOR_ADMINISTRATORS: [(&str, &str); 16] = [
    ("GET", "/jobs/{id}"),
    ("GET", "/jobs/{id}/estimate"),
    ("GET", "/projects/{id}"),
    ("GET", "/projects/{id}/members"),
    ("GET", "/projects/{id}/name"),
    ("GET", "/requests/{id}"),
    ("GET", "/users/{id}/lost-projects"),
    ("POST", "/jobs/{id}/cancel"),
    ("PATCH", "/projects/{id}"),
    ("POST", "/requests/{id}/decision"),
    ("PATCH", "/users/{id}"),
    ("PUT", "/users/{id}/calibration/{device}"),
    ("DELETE", "/users/{id}/calibration/{device}"),
    ("DELETE", "/notices/{id}"),
    ("DELETE", "/projects/{id}"),
    ("DELETE", "/users/{id}"),
];

/// What Ada has, each by its id.
struct Belongings {
    user: String,
    project: String,
    token: String,
    job: String,
    file: String,
    version: String,
    request: String,
    notice: String,
}

impl Belongings {
    /// Has Ada make one of everything in a project of hers. Her job has ended, with a result, an error and files.
    async fn create(shared: &SharedCloud, project: String) -> Self {
        let ada = shared.sign_in("ada").await;
        let create = async |path: &str, new: Value, id: &str| {
            let answer = ada.change(POST, path, &new).await;
            assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
            read_text(&answer.json()[id])
        };
        ada.create_token(None).await;
        let new = json!({"device": "loke", "project_id": project, "calibration_date": SECRET});
        let job = create("/api/v1/jobs", new, "job_id").await;
        end_job(shared, &job).await;
        let content = format!("OPENQASM 3.0; // {SECRET}");
        let new = json!({"path": format!("pairs/{SECRET}.qasm"), "content": content});
        let file = create(&format!("/api/v1/projects/{project}/files"), new, "id").await;
        let versions = format!("/api/v1/projects/{project}/files/{file}/versions");
        let version = create(&versions, json!({"message": SECRET}), "id").await;
        let wish = json!({"kind": "pulses", "project_id": project});
        let new = json!({"wish": wish, "reason": "Please."});
        let request = create("/api/v1/requests", new, "id").await;
        let root = shared.sign_in("root").await;
        let new = json!({"title": "For Ada", "body": "Hello.", "emails": ["ada@example.com"]});
        let told = root.change(POST, "/api/v1/notices", &new).await.json();
        Self {
            user: read_text(&ada.get("/api/v1/me").await.json()["id"]),
            token: read_text(&ada.get("/api/v1/tokens").await.json()["data"][0]["id"]),
            notice: read_text(&told[0]["id"]),
            project,
            job,
            file,
            version,
            request,
        }
    }

    /// Writes the path of a route with these ids. None if it is about nothing that one person has.
    fn fill(&self, path: &str) -> Option<String> {
        let id = match path.split('/').nth(1).unwrap() {
            "projects" => &self.project,
            "tokens" => &self.token,
            "jobs" => &self.job,
            "requests" => &self.request,
            "notices" => &self.notice,
            "users" => &self.user,
            _ => return None,
        };
        path.contains("{id}").then(|| {
            path.replace("{id}", id)
                .replace("{user_id}", &self.user)
                .replace("{file_id}", &self.file)
                .replace("{version_id}", &self.version)
                .replace("{device}", "loke")
        })
    }
}

#[tokio::test]
async fn nothing_of_anyone_is_shown_to_a_stranger() {
    let shared = SharedCloud::start().await;
    let open = [
        "/health",
        "/auth/providers",
        "/auth/{provider}/login",
        "/auth/{provider}/callback",
        "/auth/sign-in",
        "/public-key",
        "/privacy",
        "/registrations",
    ];
    let mut count = 0;
    for (method, path) in list_routes(&shared).await {
        if open.contains(&path.as_str()) {
            continue;
        }
        let request = axum::http::Request::builder()
            .method(method.clone())
            .uri(format!("/api/v1{path}"))
            .body(axum::body::Body::empty());
        let answer = shared.cloud.send(request.unwrap()).await;
        assert_eq!(
            answer.status,
            StatusCode::UNAUTHORIZED,
            "{method} {path}: {}",
            answer.body
        );
        count += 1;
    }
    assert!(count >= 15, "{count} routes were asked");
}

#[tokio::test]
async fn what_is_one_persons_is_not_there_for_another() {
    let (shared, _sockets) = start_with_loke().await;
    let ada = shared.sign_in("ada").await;
    let personal = read_text(&ada.get("/api/v1/projects").await.json()["data"][0]["id"]);
    let belongings = Belongings::create(&shared, personal).await;
    let eve = shared.sign_in("eve").await;

    let mut count = 0;
    for (method, path) in list_routes(&shared).await {
        let Some(filled) = belongings.fill(&path) else {
            continue;
        };
        let answer = ask(&eve, &method, &path, &filled).await;
        let is_for_administrators = path.starts_with("/users/") || path == "/notices/{id}";
        let expected = if is_for_administrators {
            StatusCode::FORBIDDEN
        } else {
            StatusCode::NOT_FOUND
        };
        assert_eq!(answer.status, expected, "{method} {path}: {}", answer.body);
        count += 1;
    }
    assert!(count >= 18, "{count} routes were asked");
}

#[tokio::test]
async fn what_one_person_makes_and_measures_is_not_there_for_an_administrator() {
    let (shared, _sockets) = start_with_loke().await;
    let root = shared.sign_in("root").await;
    let new = json!({"name": "Notes", "owner_email": "ada@example.com", "qpu_seconds": 60});
    let project = root.change(POST, "/api/v1/projects", &new).await.json();
    let belongings = Belongings::create(&shared, read_text(&project["id"])).await;

    let mut count = 0;
    for (method, path) in list_routes(&shared).await {
        let Some(filled) = belongings.fill(&path) else {
            continue;
        };
        if FOR_ADMINISTRATORS.contains(&(method.as_str(), &path)) {
            continue;
        }
        let answer = ask(&root, &method, &path, &filled).await;
        let is_refused = [StatusCode::FORBIDDEN, StatusCode::NOT_FOUND].contains(&answer.status);
        assert!(is_refused, "{method} {path}: {}", answer.status);
        count += 1;
    }
    assert!(count >= 18, "{count} routes were refused");
    for (path, id) in [
        ("/jobs", &belongings.job),
        ("/projects", &belongings.project),
        ("/requests", &belongings.request),
    ] {
        let all = format!("/api/v1{path}?all=true&to_decide=true");
        assert!(root.get(&all).await.body.contains(id), "{path}");
    }
    let statistics = root.get("/api/v1/statistics/jobs").await.json();
    assert_eq!(statistics.as_array().unwrap().len(), 1);
    for path in list_lists(&shared).await {
        let all = format!("/api/v1{path}?all=true&to_decide=true");
        let answer = root.get(&all).await;
        assert_eq!(answer.status, StatusCode::OK, "{path}: {}", answer.body);
        assert!(!answer.body.contains(SECRET), "{path}: {}", answer.body);
    }
    for (method, path) in FOR_ADMINISTRATORS {
        let filled = belongings.fill(path).unwrap();
        let answer = ask(&root, &method.parse().unwrap(), path, &filled).await;
        // The job has ended, so that it is not cancelled any more.
        let is_done = answer.status.is_success() || answer.status == StatusCode::CONFLICT;
        assert!(is_done, "{method} {path}: {}", answer.body);
        assert!(!answer.body.contains(SECRET), "{path}: {}", answer.body);
    }
}

/// Starts a cloud with a device that is online as long as the sockets are there.
async fn start_with_loke() -> (SharedCloud, [Socket; 2]) {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let mut events = Socket::open(address, "ws", "loke").await.unwrap();
    events.tell("initialized", describe_device("loke")).await;
    let link = Socket::open(address, "links", "loke").await.unwrap();
    let ada = shared.sign_in("ada").await;
    ada.wait_for_loke(true).await;
    (shared, [events, link])
}

/// Has a job be over, with the secret in all that is kept of it.
async fn end_job(shared: &SharedCloud, job: &str) {
    shared
        .cloud
        .write(&format!("jobs/circuits/{job}.json"), SECRET);
    shared.cloud.write(&format!("jobs/data/{job}.npz"), SECRET);
    let statement = "UPDATE jobs SET status = 'failed', reason = 'bartimaeus', circuit_name = 'bartimaeus', \
         result = '{\"memory\": \"bartimaeus\"}', delivery = 'kept', data = 'kept', updated_at = 1";
    shared.cloud.run_sql(statement).await;
}

/// Lists the routes of the API, as it describes them itself.
async fn list_routes(shared: &SharedCloud) -> Vec<(Method, String)> {
    let description: Value = shared.cloud.get("/api/v1/openapi.json").await.json();
    let mut routes = Vec::new();
    for (path, methods) in description["paths"].as_object().unwrap() {
        for method in methods.as_object().unwrap().keys() {
            routes.push((method.to_uppercase().parse().unwrap(), path.clone()));
        }
    }
    routes
}

/// Lists the paths that give a list or the like, and so name nothing. That of the events never ends.
async fn list_lists(shared: &SharedCloud) -> Vec<String> {
    let routes = list_routes(shared).await.into_iter();
    routes
        .filter(|(method, path)| *method == Method::GET && !path.contains('{'))
        .map(|(_, path)| path)
        .filter(|path| path != "/events" && !path.starts_with("/auth/"))
        .collect()
}

/// Asks a route for something that it can give or do, if the one who asks may.
async fn ask(browser: &Browser<'_>, method: &Method, path: &str, filled: &str) -> Answer {
    let filled = format!("/api/v1{filled}?folder=pairs&since=0");
    let body = write_body(path, method);
    browser.change(method.clone(), &filled, &body).await
}

/// What a route asks for, so that it is not the request that is refused.
fn write_body(path: &str, method: &Method) -> Value {
    if path.contains("/encryption/devices/") {
        return json!({"fingerprint": "0000"});
    }
    if path.contains("/encryption/") {
        return json!({"code": "0000"});
    }
    let name = path.rsplit('/').next().unwrap();
    match (name, method) {
        ("files", &Method::PATCH) => json!({"folder": "pairs", "path": "triples"}),
        ("files" | "{file_id}", _) => json!({"path": "bell.qasm"}),
        ("content", _) => json!({"content": ""}),
        ("encryption", _) => json!({"is_encrypted": true}),
        ("changes", _) => json!({"client_id": "a", "revision": 0, "changes": []}),
        ("cursor", _) => json!({"client_id": "a"}),
        ("decision", _) => json!({"is_granted": true}),
        ("members", _) => json!({"email": "root@example.com"}),
        _ => json!({}),
    }
}

fn read_text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}
