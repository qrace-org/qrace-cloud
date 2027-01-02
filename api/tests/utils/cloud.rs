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

//! A cloud for one test, and what is asked of it.

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::Router;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use http_body_util::BodyExt;
use qrace_cloud::libs::db::Db;
use qrace_cloud::services::accounts::{Keys, Member, ProjectKeys};
use qrace_cloud::{Cloud, Config};
use serde_json::Value;
use tempfile::TempDir;
use tokio::net::TcpListener;
use tower::ServiceExt;

use crate::utils::database::TestDatabase;
use crate::utils::runner::PUBLIC_KEY;

const CLOUD_KEY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/cloud-key.pem");
const CLIENT: ([u8; 4], u16) = ([203, 0, 113, 7], 50000);

/// A cloud with a database of its own, which goes with it.
pub struct TestCloud {
    pub config: Config,
    pub cloud: Cloud,
    router: Router,
    folder: TempDir,
    database: TestDatabase,
}

/// What a cloud answered.
pub struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Answer {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

impl TestCloud {
    /// Starts a cloud with more settings than those every cloud must have.
    pub async fn start(settings: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let settings = settings.replace("{folder}", folder.path().to_str().unwrap());
        let database = TestDatabase::create().await;
        let config = format!(
            "database.url = \"{}\"\nserver.url = \"http://127.0.0.1:8012\"\nserver.folder = \"{}\"\n{settings}",
            database.url,
            folder.path().display()
        );
        std::fs::copy(CLOUD_KEY, folder.path().join("private-key.pem")).unwrap();
        let config = Config::parse(&config).unwrap();
        let cloud = Cloud::start(config.clone()).await.unwrap();
        let router = cloud
            .router()
            .layer(MockConnectInfo(SocketAddr::from(CLIENT)));
        Self {
            config,
            cloud,
            router,
            folder,
            database,
        }
    }

    /// Writes a file into the folder of the cloud, which its settings call `{folder}`.
    pub fn write(&self, name: &str, text: &str) {
        let file = self.folder.path().join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// Serves the cloud on a port too, as a WebSocket needs, and gives its address.
    pub async fn serve(&self) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = self.router.clone();
        tokio::spawn(async move { axum::serve(listener, router).await });
        address
    }

    pub async fn send(&self, request: Request<Body>) -> Answer {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        let body = String::from_utf8(bytes.to_vec()).unwrap();
        Answer {
            status: parts.status,
            headers: parts.headers,
            body,
        }
    }

    pub async fn get(&self, path: &str) -> Answer {
        self.send(Request::get(path).body(Body::empty()).unwrap())
            .await
    }

    /// How many files there are below a folder of the cloud's own.
    pub fn count_files(&self, name: &str) -> usize {
        let kinds = std::fs::read_dir(self.folder.path().join(name)).unwrap();
        let count = |kind: PathBuf| std::fs::read_dir(kind).unwrap().count();
        kinds.map(|kind| count(kind.unwrap().path())).sum()
    }

    /// What is in each file below a folder of the cloud's own.
    pub fn read_files(&self, name: &str) -> Vec<Vec<u8>> {
        let kinds = std::fs::read_dir(self.folder.path().join(name)).unwrap();
        let files = kinds.flat_map(|kind| std::fs::read_dir(kind.unwrap().path()).unwrap());
        files
            .map(|file| std::fs::read(file.unwrap().path()).unwrap())
            .collect()
    }

    /// Adds a device whose runner is registered already.
    pub async fn add_device(&self, name: &str) {
        let db = Db::connect(&self.database.url).await.unwrap();
        sqlx::query("INSERT INTO devices (name, public_key, registered_at) VALUES ($1, $2, 0)")
            .bind(name)
            .bind(PUBLIC_KEY)
            .execute(db.pool())
            .await
            .unwrap();
        db.close().await;
    }

    /// Changes the database behind the back of the cloud, as time would.
    pub async fn run_sql(&self, statement: &'static str) {
        let db = Db::connect(&self.database.url).await.unwrap();
        sqlx::query(statement).execute(db.pool()).await.unwrap();
        db.close().await;
    }

    /// Encrypts a project, with the keys that its owner has opened in a browser. There is no route for it yet.
    pub async fn encrypt(&self, project_id: &str, cookie: &str) {
        let (_, session) = cookie.split_once('=').unwrap();
        let db = Db::connect(&self.database.url).await.unwrap();
        let pair = Keys::new(db.clone())
            .open_in_session(session)
            .await
            .unwrap();
        let statement = "SELECT owner_id FROM projects WHERE id = $1";
        let owner: String = sqlx::query_scalar(statement)
            .bind(project_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
        let member = Member {
            project_id,
            user_id: &owner,
            token_id: None,
            pair: pair.as_ref(),
        };
        ProjectKeys::new(db.clone()).encrypt(member).await.unwrap();
        db.close().await;
    }

    /// Reads what statements give, each one text in a row, behind the back of the cloud.
    pub async fn read_texts(&self, statements: &[&'static str]) -> Vec<String> {
        let db = Db::connect(&self.database.url).await.unwrap();
        let mut texts: Vec<String> = Vec::new();
        for statement in statements {
            let found = sqlx::query_scalar(*statement).fetch_all(db.pool()).await;
            texts.extend(found.unwrap());
        }
        db.close().await;
        texts
    }

    /// Asks as a program does, with a token, and sends JSON.
    pub async fn send_with(&self, token: &str, method: Method, path: &str, body: &Value) -> Answer {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json");
        let request = request.body(Body::from(body.to_string())).unwrap();
        self.send(request).await
    }

    /// Asks as a program does, with a token.
    pub async fn get_with(&self, token: &str, path: &str) -> Answer {
        let request = Request::get(path).header("authorization", format!("Bearer {token}"));
        self.send(request.body(Body::empty()).unwrap()).await
    }
}
