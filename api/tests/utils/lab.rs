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

//! A cloud with a device and a program that has jobs run on it.

use std::net::SocketAddr;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use num_complex::Complex64;
use qrace_control::dataset::{self, Attributes, Axis, Dataset, Values, Variable};
use serde_json::{Value, json};

use super::browser::{Browser, SharedCloud};
use super::cloud::Answer;
use super::encryption::{create_project, sign_in};
use super::runner::{Asked, JobKeys, Socket, describe_device, encrypt};

pub const JOBS: &str = "/api/v1/jobs";
const POST: Method = Method::POST;

/// A cloud with a device that has told of itself, and a program that asks for jobs on it.
pub struct Lab {
    pub shared: SharedCloud,
    pub address: SocketAddr,
    /// Of Ada, for her own project.
    pub token: String,
    pub events: Socket,
}

/// A job as the program that asked for it knows it.
pub struct Ticket {
    pub id: String,
    pub token: String,
}

impl Lab {
    pub async fn start(more: &str) -> Self {
        let shared = SharedCloud::start_with_devices(more, &["loke", "thor"]).await;
        let address = shared.cloud.serve().await;
        let ada = shared.sign_in("ada").await;
        let project = get_project(&ada).await;
        let token = ada.create_token(project["id"].as_str()).await;
        let mut events = Socket::open(address, "ws", "loke").await.unwrap();
        events.tell("initialized", describe_device("loke")).await;
        Self {
            shared,
            address,
            token,
            events,
        }
    }

    /// Starts one where the project is encrypted, and is not only Ada's.
    pub async fn start_encrypted() -> Self {
        let mut lab = Self::start("").await;
        let ada = sign_in(&lab.shared, "ada").await;
        let id = create_project(&lab.shared, &ada).await;
        let token = ada.create_token(Some(&id)).await;
        drop(ada);
        lab.token = token;
        lab
    }

    /// Opens the link of a device whose runner has just started with these keys.
    pub async fn open_sealed_link(&self, keys: &JobKeys) -> Socket {
        let link = Socket::open_link_with(self.address, keys, "loke").await;
        self.wait_until_online(true).await;
        link
    }

    /// Opens the link of the device, and waits until the cloud has it.
    pub async fn open_link(&self) -> Socket {
        let link = Socket::open(self.address, "links", "loke").await.unwrap();
        self.wait_until_online(true).await;
        link
    }

    pub async fn close_link(&self, link: Socket) {
        link.close().await;
        self.wait_until_online(false).await;
    }

    pub async fn wait_until_online(&self, is_online: bool) {
        while self.get("/api/v1/devices/loke").await["is_online"] != is_online {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    }

    pub async fn get(&self, path: &str) -> Value {
        self.shared.cloud.get_with(&self.token, path).await.json()
    }

    pub async fn ask_for_job(&self) -> Answer {
        let new = json!({"device": "loke", "calibration_date": null});
        let path = format!("{JOBS}/");
        self.shared
            .cloud
            .send_with(&self.token, POST, &path, &new)
            .await
    }

    pub async fn create_job(&self) -> Ticket {
        let answer = self.ask_for_job().await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        let job = answer.json();
        assert_eq!(job["upload_url"], "http://127.0.0.1:8012/api/v1/uploads");
        Ticket {
            id: job["job_id"].as_str().unwrap().to_owned(),
            token: job["access_token"].as_str().unwrap().to_owned(),
        }
    }

    pub async fn upload(&self, job: &Ticket) -> Answer {
        self.upload_file(&job.token, &write_file(&job.id)).await
    }

    pub async fn upload_file(&self, token: &str, file: &str) -> Answer {
        let form = format!(
            "--edge\r\ncontent-disposition: form-data; name=\"upload_file\"; filename=\"job.json\"\r\n\r\n{file}\r\n--edge--\r\n"
        );
        let request = Request::post("/api/v1/uploads")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "multipart/form-data; boundary=edge")
            .body(Body::from(form));
        self.shared.cloud.send(request.unwrap()).await
    }

    /// Creates a job, and has the device take it.
    pub async fn deliver_job(&self, link: &mut Socket) -> Ticket {
        let job = self.create_job().await;
        let (uploaded, _) = tokio::join!(self.upload(&job), take_job(link, 200, b"{}"));
        assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
        job
    }

    /// Has the jobs be there for long, so that they can have run for long.
    pub async fn grow_old(&self) {
        let cloud = &self.shared.cloud;
        cloud.run_sql("UPDATE jobs SET created_at = 0").await;
    }

    /// Has circuits checked that are not a job.
    pub async fn check(&self, token: &str, body: &Value) -> Answer {
        let path = "/api/v1/devices/loke/check";
        self.shared.cloud.send_with(token, POST, path, body).await
    }

    /// Asks over HTTP for what a job measured, as the answer comes piece by piece there.
    pub async fn download(&self, job: &Ticket) -> reqwest::Response {
        let url = format!("http://{}{JOBS}/{}/data", self.address, job.id);
        let request = reqwest::Client::new().get(url).bearer_auth(&job.token);
        request.send().await.unwrap()
    }

    pub async fn get_job(&self, job: &Ticket) -> Value {
        self.get(&format!("{JOBS}/{}", job.id)).await
    }

    pub async fn tell(&mut self, job: &Ticket, status: &str, more: Value) -> Value {
        let mut update = json!({"job_id": job.id, "device": "loke", "status": status});
        let fields = more.as_object().unwrap().clone();
        update.as_object_mut().unwrap().extend(fields);
        self.events.tell("job_updated", update).await
    }
}

/// The file of a job with one circuit, whose qubit was measured in two shots.
pub fn make_data() -> Vec<u8> {
    let circuits = json!([{"name": "bell", "num_clbits": 1, "measurements": [[2, 0]]}]);
    let shots = Axis {
        values: vec![0.0, 1.0],
        attributes: Attributes::new(),
    };
    let points = Variable {
        axes: vec!["shot".to_owned()],
        values: Values::Complex(vec![Complex64::new(0.5, -1.0), Complex64::new(1.5, 1.0)]),
        attributes: Attributes::new(),
    };
    let file = Dataset {
        attributes: Attributes::from([("circuits".to_owned(), circuits)]),
        axes: [("shot".to_owned(), shots)].into(),
        variables: [("circuit0_measurement0".to_owned(), points)].into(),
    };
    dataset::to_npz(&file).unwrap()
}

/// Answers for the runner while the cloud delivers a job, and gives the request for a token and the one with the job.
pub async fn take_job(link: &mut Socket, status: u16, body: &[u8]) -> (Asked, Asked) {
    let claims = give_token(link).await;
    let job = link.read_request().await;
    link.answer(&job, status, body).await;
    (claims, job)
}

/// Answers the cloud when it asks for a token, and gives what it asked.
pub async fn give_token(link: &mut Socket) -> Asked {
    let asked = link.read_request().await;
    assert_eq!(asked.what(), "POST /loke/token");
    let answer = json!({"access_token": encrypt("a-job-token"), "token_type": "bearer"});
    link.answer(&asked, 200, answer.to_string().as_bytes())
        .await;
    asked
}

/// Answers what the cloud asks next, and gives what it was.
pub async fn answer(link: &mut Socket, status: u16, body: &Value) -> Asked {
    let asked = link.read_request().await;
    link.answer(&asked, status, body.to_string().as_bytes())
        .await;
    asked
}

/// Answers the cloud that there is no such thing, and gives what it asked.
pub async fn refuse(link: &mut Socket) -> String {
    let asked = link.read_request().await;
    link.answer(&asked, 404, b"{}").await;
    asked.what()
}

pub fn write_file(job_id: &str) -> String {
    let circuit = json!({"name": "bell", "qasm": "OPENQASM 3.0;", "num_clbits": 1});
    json!({"job_id": job_id, "params": {"circuits": [circuit], "shots": 2}}).to_string()
}

pub async fn get_project(browser: &Browser<'_>) -> Value {
    browser.get("/api/v1/projects").await.json()["data"][0].clone()
}
