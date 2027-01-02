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

//! An API of one of the test devices, with a mock cloud, and the requests the cloud and clients
//! make of it

use std::net::{IpAddr, SocketAddr};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use base64::Engine;
use chrono::{DateTime, TimeDelta, Utc};
use qrace_runner::http::Api;
use qrace_runner::libs::config;
use qrace_runner::libs::config::{Devices, SettingsContext};
use qrace_runner::libs::db::Db;
use qrace_runner::services::access;
use qrace_runner::services::access::User;
use qrace_runner::services::bookings;
use qrace_runner::services::bookings::{Booking, TaskType};
use qrace_runner::services::devices;
use qrace_runner::services::devices::{DeviceParameters, parameters};
use qrace_runner::services::jobs::{Job, JobStatus, JobsStore, Stage};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::cloud::{MockCloud, fixture, private_key};

pub const JWT_SECRET: &str = "78e79946910251b0db6237d5eb38ece76225cf613da22b79ff4fe76d534c14fc";
pub const NONCE_TTL: f64 = 200.0;

/// The test devices, with the runner config and calibration seed of each
pub const DEVICES: [(&str, &str, &str); 3] = [
    (
        "system_test",
        "runner_config.toml",
        "dummy_system.seed.toml",
    ),
    ("sim_1q", "runner_config.simq1.toml", "sim_1q.seed.toml"),
    ("sim_2q", "runner_config.simq2.toml", "sim_2q.seed.toml"),
];

/// What the API answered, read whole
pub struct Response {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Response {
    /// The body as JSON, or null where it is none
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    /// The body's `detail`, as errors carry
    pub fn detail(&self) -> Value {
        self.json()["detail"].clone()
    }

    /// The header of the name, empty where there is none
    pub fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    }

    /// The status and body, for comparing both at once
    pub fn both(&self) -> (u16, Value) {
        (self.status.as_u16(), self.json())
    }
}

/// What the cloud signs a request with
#[derive(Clone)]
pub struct Cloud {
    pub user_id: String,
    pub is_admin: Option<String>,
    /// whether the cloud says that the user has leave to calibrate the device
    pub is_calibrator: bool,
    pub request_id: String,
    pub timestamp: String,
}

/// The time now, in seconds since 1970
pub fn now_seconds() -> f64 {
    Utc::now().timestamp_micros() as f64 / 1e6
}

/// A new id of a job or a request
pub fn uuid4() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// A request of the cloud's, signed for the user
pub fn cloud_user(user_id: &str) -> Cloud {
    Cloud {
        user_id: user_id.to_owned(),
        is_admin: None,
        is_calibrator: false,
        request_id: uuid4(),
        timestamp: format!("{:.6}", now_seconds()),
    }
}

/// A request of the cloud's, signed for a user who has leave to calibrate the device
pub fn cloud_calibrator(user_id: &str) -> Cloud {
    Cloud {
        is_calibrator: true,
        ..cloud_user(user_id)
    }
}

/// A request of the cloud's, signed as an admin
pub fn cloud_admin() -> Cloud {
    Cloud {
        is_admin: Some("True".to_owned()),
        ..cloud_user("")
    }
}

impl Cloud {
    /// The cloud's signature of the message
    pub fn sign(message: &str) -> String {
        private_key("cloud_private_key.pem")
            .sign(message.as_bytes())
            .expect("a signature")
    }

    /// The headers of the request of the method and path
    pub fn headers(&self, method: &str, path: &str) -> Vec<(String, String)> {
        let path = path.split('?').next().unwrap_or_default();
        let admin = self.is_admin.clone().unwrap_or_default();
        let mut message = format!(
            "{}|{}|{}|{admin}|{method}|{path}",
            self.user_id, self.request_id, self.timestamp
        );
        if self.is_calibrator {
            message += "|True";
        }
        let mut headers = vec![
            ("x-qrace-user-id".to_owned(), self.user_id.clone()),
            ("x-qrace-request-id".to_owned(), self.request_id.clone()),
            ("x-qrace-timestamp".to_owned(), self.timestamp.clone()),
            ("x-qrace-signature".to_owned(), Self::sign(&message)),
        ];
        if let Some(is_admin) = &self.is_admin {
            headers.push(("x-qrace-is-admin".to_owned(), is_admin.clone()));
        }
        if self.is_calibrator {
            headers.push(("x-qrace-is-calibrator".to_owned(), "True".to_owned()));
        }
        headers
    }
}

/// The API of the test devices, with its mock cloud, its database and its folder
pub struct TestApi {
    pub router: Router,
    pub cloud: MockCloud,
    pub devices: Devices,
    pub db: Db,
    pub device: String,
    pub folder: tempfile::TempDir,
}

/// The settings of the device in a folder of its own, as the Python tests set them
pub fn settings(
    folder: &std::path::Path,
    device: (&str, &str, &str),
    cloud_url: &str,
    extra: &[(&str, &str)],
) -> Devices {
    let (name, runner, seed) = device;
    let fixture = |name: &str| fixture(name).display().to_string();
    let root = |name: &str| {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        root.join(name).display().to_string()
    };
    let port = cloud_url.rsplit(':').next().unwrap_or_default();
    let mut values = vec![
        ("APP_SETTINGS", "test".to_owned()),
        ("DEFAULT_PREFIX", name.to_owned()),
        ("STORAGE_ROOT", folder.join("storage").display().to_string()),
        ("STORAGE_PREFIX_DIRNAME", name.to_owned()),
        ("CONFIG", fixture(runner)),
        // a copy, which a recalibration writes to
        ("CALIBRATION_SEED", {
            let copy = folder.join(seed);
            std::fs::copy(super::cloud::fixture(seed), &copy).expect("a seed file");
            copy.display().to_string()
        }),
        ("CLOUD_URL", format!("http://127.0.0.1:{port}")),
        ("MACHINE_ROOT_URL", "http://localhost:8010".to_owned()),
        ("CLOUD_PUBLIC_KEY_PATH", fixture("cloud_public_key.pem")),
        ("PRIVATE_KEY_FILE", fixture("private-runner-key.pem")),
        (
            "BOOKING_DB_URL",
            format!("sqlite:///{}", folder.join("booking.db").display()),
        ),
        ("JWT_SECRET", JWT_SECRET.to_owned()),
        ("JWT_TTL", "120".to_owned()),
        ("CLOUD_NONCE_TTL", NONCE_TTL.to_string()),
        ("MAX_TIME_SLOT_LENGTH", "3600".to_owned()),
        ("MIN_TIME_SLOT_LENGTH", "2".to_owned()),
        ("MAX_SLOTS_PER_DAY", "2".to_owned()),
        ("MAX_IDLE_TIME", "1".to_owned()),
        ("DEFAULT_RECALIBRATION_INTERVAL", "10".to_owned()),
        ("CLOUD_RESPONSE_TIMEOUT", "2".to_owned()),
        ("CLOUD_CONNECTION_TIMEOUT", "1".to_owned()),
        ("CLOUD_CONNECTION_MAX_ATTEMPTS", "1".to_owned()),
        ("CLOUD_MAX_RECONNECTION_DELAY", "0".to_owned()),
        ("CORS_ORIGINS", "testclient,localhost,127.0.0.1".to_owned()),
        // the dummy clusters only: no test reaches an instrument
        (
            "HARDWARE_CONFIG_FILE",
            fixture("dummy-hardware-config.json"),
        ),
        ("INSTRUMENTS_FILE", fixture("dummy-instruments.yml")),
        (
            "CALIBRATION_NODE_CONFIG_FILE",
            root("examples/node_config.example.toml"),
        ),
        (
            "CALIBRATION_DEVICE_CONFIG_FILE",
            root("examples/calib_device_config.example.toml"),
        ),
        (
            "CALIBRATION_SPI_CONFIG_FILE",
            fixture("dummy_spi_config.calib.toml"),
        ),
    ];
    for (key, value) in extra {
        values.retain(|(name, _)| name != key);
        values.push((key, (*value).to_owned()));
    }
    let env_file = folder.join(format!("{name}.env"));
    let text: String = values
        .iter()
        .map(|(key, value)| format!("QRACE_RUNNER_{key}={value}\n"))
        .collect();
    std::fs::write(&env_file, text).expect("an env file");
    let context = SettingsContext {
        environment: Default::default(),
        current_dir: folder.to_owned(),
        app_root: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")),
    };
    Devices::load(&[env_file], &context).expect("the test settings")
}

impl TestApi {
    /// The API, speaking for the first device
    pub async fn start() -> Self {
        Self::of(0).await
    }

    /// The API, speaking for the device of the index
    pub async fn of(device: usize) -> Self {
        Self::with(device, |_| Vec::new()).await
    }

    /// An API of the device, with the settings the function gives, of files it may make
    /// in the folder
    pub async fn with(
        device: usize,
        extra: impl FnOnce(&std::path::Path) -> Vec<(&'static str, String)>,
    ) -> Self {
        let folder = tempfile::tempdir().expect("a folder");
        let cloud = MockCloud::start().await;
        let extra = extra(folder.path());
        let extra: Vec<(&str, &str)> = extra
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        let devices = settings(folder.path(), DEVICES[device], &cloud.url, &extra);
        let api = Api::start(&devices).await.expect("an API");
        let db = Db::connect(&devices.default_device().booking_db_url)
            .await
            .expect("a database");
        Self {
            router: api.router(),
            cloud,
            devices,
            db,
            device: DEVICES[device].0.to_owned(),
            folder,
        }
    }

    /// Sends a request and reads the whole answer
    pub async fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(String, String)],
        body: impl Into<Body>,
    ) -> Response {
        self.send_from(None, method, path, headers, body).await
    }

    /// Sends a request from the address, or from none, and reads the whole answer
    pub async fn send_from(
        &self,
        address: Option<IpAddr>,
        method: &str,
        path: &str,
        headers: &[(String, String)],
        body: impl Into<Body>,
    ) -> Response {
        let mut request = Request::builder()
            .method(Method::from_bytes(method.as_bytes()).expect("a method"))
            .uri(path)
            .header("host", "testserver");
        for (name, value) in headers {
            request = request.header(name, value);
        }
        if let Some(address) = address {
            request = request.extension(ConnectInfo(SocketAddr::new(address, 50_000)));
        }
        let request = request.body(body.into()).expect("a request");
        let response = self
            .router
            .clone()
            .oneshot(request)
            .await
            .expect("a response");
        let (parts, body) = response.into_parts();
        Response {
            status: parts.status,
            headers: parts.headers,
            body: axum::body::to_bytes(body, usize::MAX)
                .await
                .expect("a body")
                .to_vec(),
        }
    }

    /// Sends a request that nobody signed
    pub async fn anonymous(&self, method: &str, path: &str) -> Response {
        self.send(method, path, &[], Body::empty()).await
    }

    /// A request the cloud signed, with no body
    pub async fn cloud(&self, method: &str, path: &str, from: &Cloud) -> Response {
        self.send(method, path, &from.headers(method, path), Body::empty())
            .await
    }

    /// A GET signed for the user
    pub async fn get(&self, path: &str, user_id: &str) -> Response {
        self.cloud("GET", path, &cloud_user(user_id)).await
    }

    /// A request signed as an admin of the cloud
    pub async fn admin(&self, method: &str, path: &str) -> Response {
        self.cloud(method, path, &cloud_admin()).await
    }

    /// A POST of the JSON body
    pub async fn json(&self, path: &str, from: &Cloud, body: &Value) -> Response {
        self.send_json("POST", path, from, body).await
    }

    /// A request with the JSON body
    pub async fn send_json(
        &self,
        method: &str,
        path: &str,
        from: &Cloud,
        body: &Value,
    ) -> Response {
        let mut headers = from.headers(method, path);
        headers.push(("content-type".to_owned(), "application/json".to_owned()));
        self.send(method, path, &headers, body.to_string()).await
    }

    /// Creates the user, as their first token or booking does
    pub async fn create_user(&self, id: &str) {
        access::users::get_or_create(&self.db, id, "example")
            .await
            .expect("a user");
    }

    /// A new user, of an id of their own
    pub async fn new_user(&self) -> String {
        let id = uuid4();
        self.create_user(&id).await;
        id
    }

    /// Books from `starts_in` seconds from now for `duration` seconds
    pub async fn book(&self, user_id: &str, starts_in: f64, duration: f64) -> Response {
        let start = Utc::now() + seconds(starts_in);
        self.book_at(user_id, start, start + seconds(duration))
            .await
    }

    /// Books the device for the user
    pub async fn book_at(
        &self,
        user_id: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Response {
        let body = json!({"start_utc": start.to_rfc3339(), "end_utc": end.to_rfc3339()});
        self.json("/bookings", &cloud_user(user_id), &body).await
    }

    /// Books from `starts_in` seconds from now for `duration` seconds, for the user's project
    pub async fn book_for(
        &self,
        (user_id, project_id): (&str, &str),
        starts_in: f64,
        duration: f64,
    ) -> Response {
        let start = Utc::now() + seconds(starts_in);
        let body = json!({
            "start_utc": start.to_rfc3339(),
            "end_utc": (start + seconds(duration)).to_rfc3339(),
            "scope": "project",
            "project_id": project_id,
        });
        self.json("/bookings", &cloud_user(user_id), &body).await
    }

    /// Books from `starts_in` seconds from now for `duration` seconds, for the types of task, as one who
    /// has leave to calibrate the device
    pub async fn book_to(
        &self,
        user_id: &str,
        task_types: &[&str],
        starts_in: f64,
        duration: f64,
    ) -> Response {
        let start = Utc::now() + seconds(starts_in);
        let body = json!({
            "start_utc": start.to_rfc3339(),
            "end_utc": (start + seconds(duration)).to_rfc3339(),
            "task_types": task_types,
        });
        self.json("/bookings", &cloud_calibrator(user_id), &body)
            .await
    }

    /// Books as [`TestApi::book_to`] does and approves it, and gives the id of the booking
    pub async fn book_approved(
        &self,
        user_id: &str,
        task_types: &[&str],
        starts_in: f64,
        duration: f64,
    ) -> String {
        let booked = self.book_to(user_id, task_types, starts_in, duration).await;
        assert_eq!(booked.status, 200, "{}", booked.json());
        let id = booked.json()["id"].as_str().expect("an id").to_owned();
        assert_eq!(self.approve(&booked.json()).await.status, 200);
        id
    }

    /// Approves the booking at its times, as an admin of the cloud
    pub async fn approve(&self, booking: &Value) -> Response {
        let id = booking["id"].as_str().expect("an id");
        let times = json!({"start_utc": booking["start_utc"], "end_utc": booking["end_utc"]});
        self.send_json(
            "POST",
            &format!("/bookings/{id}/approve"),
            &cloud_admin(),
            &times,
        )
        .await
    }

    /// Stores a booking past the API's checks
    pub async fn insert_booking(
        &self,
        user_id: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> String {
        self.insert(user_id, (start, end), TaskType::Ordinary).await
    }

    /// Stores a booking for calibration that nobody has approved, past the API's checks
    pub async fn insert_pending(
        &self,
        user_id: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> String {
        self.insert(user_id, (start, end), TaskType::Calibration)
            .await
    }

    /// Stores a booking for tasks of the type, pending if they are calibrations
    async fn insert(
        &self,
        user_id: &str,
        (start, end): (DateTime<Utc>, DateTime<Utc>),
        task_type: TaskType,
    ) -> String {
        let booking = Booking {
            id: uuid4(),
            device_name: self.device.clone(),
            user_id: Some(user_id.to_owned()),
            project_id: None,
            start_utc: start,
            end_utc: end,
            total_duration: (end - start).num_microseconds().unwrap_or(0) as f64 / 1e6,
            task_types: vec![task_type],
            is_pending: task_type == TaskType::Calibration,
        };
        let mut transaction = self.db.begin_immediate().await.expect("a transaction");
        bookings::insert(&mut transaction, &booking)
            .await
            .expect("a booking");
        transaction.commit().await.expect("a commit");
        booking.id
    }

    /// The device's bookings in the database
    pub async fn stored_bookings(&self) -> Vec<Booking> {
        bookings::list(&self.db, &self.device, &Default::default())
            .await
            .expect("bookings")
    }

    /// The device's jobs
    pub fn jobs(&self) -> JobsStore {
        JobsStore::new(self.db.clone(), &self.device)
    }

    /// Writes a job of the user and status to the database
    pub async fn insert_job(&self, user_id: &str, status: JobStatus) -> Job {
        let job = Job {
            job_id: uuid4(),
            device: self.device.clone(),
            calibration_date: "2026-01-01T00:00:00Z".to_owned(),
            user_id: Some(user_id.to_owned()),
            estimated_duration: None,
            timestamps: None,
            stage: Stage::PreProcQ,
            status,
            failure_reason: None,
            cancellation_reason: None,
            download_url: None,
            result: None,
            sealed_result: None,
            sealed_reason: None,
            created_at: Some(Utc::now().to_rfc3339()),
            updated_at: Some(Utc::now().to_rfc3339()),
        };
        self.jobs().insert(&job, false).await.expect("a job");
        job
    }

    /// The user of the id, if there is one
    pub async fn user(&self, id: &str) -> Option<User> {
        access::users::get(&self.db, id).await.expect("a query")
    }

    /// Switches the device off
    pub async fn switch_off(&self) {
        let response = self.admin("POST", "/switch/off").await;
        assert_eq!(response.status, 200, "{}", response.json());
    }

    /// Whether the device is switched off
    pub async fn is_off(&self) -> bool {
        devices::switch::is_off(&self.db, &self.device)
            .await
            .expect("a query")
    }

    /// Stores what the heavy worker would publish of the device
    pub async fn publish(&self) {
        publish(&self.db, self.devices.default_device()).await;
    }

    /// The job's token, as the cloud gets it from `/token` and decrypts it
    pub async fn token(&self, user_id: &str, job_id: &str) -> String {
        self.token_for(user_id, job_id, Value::Null).await
    }

    /// The token of a job that is for a project, unless this is null
    pub async fn token_for(&self, user_id: &str, job_id: &str, project_id: Value) -> String {
        let body = json!({"user_id": user_id, "job_id": job_id, "project_id": project_id});
        let response = self.json("/token", &cloud_user(user_id), &body).await;
        assert_eq!(response.status, 200, "{}", response.json());
        decrypt_token(response.json()["access_token"].as_str().unwrap_or_default())
    }

    /// Uploads the job file with the job's token
    pub async fn upload(&self, token: &str, content: &str, query: &str) -> Response {
        let (content_type, body) = get_upload_form(content);
        let headers = [
            ("authorization".to_owned(), format!("Bearer {token}")),
            content_type,
        ];
        self.send("POST", &format!("/jobs{query}"), &headers, body)
            .await
    }

    /// Uploads a job of the user, giving its id
    pub async fn submit(&self, user_id: &str) -> (String, Response) {
        let job_id = uuid4();
        let token = self.token(user_id, &job_id).await;
        let response = self.upload(&token, &job_file(&job_id), "").await;
        (job_id, response)
    }
}

/// The form that uploads the job file: its content type's header, and its body
pub fn get_upload_form(content: &str) -> ((String, String), String) {
    let content_type = "multipart/form-data; boundary=b".to_owned();
    let body = format!(
        "--b\r\ncontent-disposition: form-data; name=\"upload_file\"; \
         filename=\"job.json\"\r\ncontent-type: application/json\r\n\r\n{content}\r\n--b--\r\n"
    );
    (("content-type".to_owned(), content_type), body)
}

/// Stores what the device's heavy worker would publish of it
pub async fn publish(db: &Db, settings: &config::DeviceSettings) {
    use qrace_runner::libs::config::device_parameters::{Device, DeviceCalibration, RunnerConfig};
    let config = RunnerConfig::from_toml(&settings.config, &settings.calibration_seed)
        .expect("a runner config");
    let device = Device::from_config(&config).expect("a device");
    let calibration = json!({
        "name": config.name, "version": "1", "qubits": [],
        "last_calibrated": "2026-01-01T00:00:00Z"
    });
    let calibration: DeviceCalibration =
        serde_json::from_value(calibration).expect("a calibration");
    let parameters = DeviceParameters {
        device_info: config::pyjson::to_model_json(&device).expect("JSON"),
        calibration_info: config::pyjson::to_model_json(&calibration).expect("JSON"),
    };
    parameters::save(db, &config.name, &parameters)
        .await
        .expect("a row");
}

/// The token that the cloud reads of the encrypted one
pub fn decrypt_token(access_token: &str) -> String {
    let encrypted = base64::engine::general_purpose::STANDARD
        .decode(access_token)
        .expect("base64");
    let token = private_key("cloud_private_key.pem")
        .decrypt(&encrypted)
        .expect("a token");
    String::from_utf8(token).expect("a JWT")
}

/// A job file of one small circuit
pub fn job_file(job_id: &str) -> String {
    json!({"job_id": job_id, "params": {
        "circuits": [{"name": "c", "qasm": "OPENQASM 3.0;"}], "shots": 10
    }})
    .to_string()
}

/// A time span of the seconds
pub fn seconds(seconds: f64) -> TimeDelta {
    TimeDelta::microseconds((seconds * 1e6) as i64)
}

/// A circuit of the statements, with its classical register
pub fn circuit(name: &str, body: &str, num_clbits: u64) -> serde_json::Value {
    let clbits = match num_clbits {
        0 => String::new(),
        count => format!("bit[{count}] c;\n"),
    };
    let qasm = format!("OPENQASM 3.0;\ninclude \"stdgates.inc\";\n{clbits}{body}\n");
    json!({"name": name, "qasm": qasm, "num_clbits": num_clbits, "metadata": {}})
}
