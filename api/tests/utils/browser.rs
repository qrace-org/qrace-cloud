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

//! Someone in a browser, who signed in with a provider.

use std::net::SocketAddr;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use url::Url;

use crate::utils::cloud::{Answer, TestCloud};
use crate::utils::login::{CLIENT_ID, CLIENT_SECRET, Fault, Person, TestProvider};

/// A mail server that is not there.
pub const MAIL: &str = "mail = { server = \"127.0.0.1\", port = 9, encryption = \"none\", from = \"cloud@example.com\" }\n";

/// The address of the cloud, from which its pages ask.
pub const ORIGIN: &str = "http://127.0.0.1:8012";

/// A cloud with one provider, where `root@example.com` may do everything.
pub struct SharedCloud {
    pub cloud: TestCloud,
    pub provider: TestProvider,
}

/// A browser that is signed in.
pub struct Browser<'a> {
    cloud: &'a TestCloud,
    pub cookie: String,
}

impl SharedCloud {
    pub async fn start() -> Self {
        Self::start_with("").await
    }

    /// Starts a cloud with more settings.
    pub async fn start_with(more: &str) -> Self {
        let provider = TestProvider::start(get_person("nobody")).await;
        let settings = format!(
            "accounts.admins = [\"Root@example.com\"]\naccounts.qpu_seconds = 60\n{more}[[logins]]\nname = \"university\"\n\
             title = \"The University\"\nkind = \"openid\"\nissuer = \"{}\"\nclient_id = \"{CLIENT_ID}\"\n\
             client_secret = \"{CLIENT_SECRET}\"",
            provider.url
        );
        Self {
            cloud: TestCloud::start(&settings).await,
            provider,
        }
    }

    /// Starts a cloud with more settings, and with devices whose runners are registered.
    pub async fn start_with_devices(more: &str, names: &[&str]) -> Self {
        let shared = Self::start_with(more).await;
        for name in names {
            shared.cloud.add_device(name).await;
        }
        shared
    }

    /// Signs in someone by the first part of their email.
    pub async fn sign_in(&self, name: &str) -> Browser<'_> {
        self.sign_in_as(get_person(name)).await
    }

    /// Signs in whom the provider says it is.
    pub async fn sign_in_as(&self, person: Person) -> Browser<'_> {
        self.provider.set(person, Fault::None);
        let begun = self
            .cloud
            .get("/api/v1/auth/university/login?return_to=/jobs")
            .await;
        assert_eq!(begun.status, StatusCode::SEE_OTHER, "{}", begun.body);
        let back = visit(begun.headers[header::LOCATION].to_str().unwrap()).await;
        let finished = self
            .cloud
            .send(ask(&back, &read_cookie(&begun, "qrace-login")))
            .await;
        assert_eq!(finished.status, StatusCode::SEE_OTHER, "{}", finished.body);
        assert_eq!(finished.headers[header::LOCATION], "/jobs");
        Browser {
            cloud: &self.cloud,
            cookie: read_cookie(&finished, "qrace-session"),
        }
    }
}

impl Browser<'_> {
    pub async fn get(&self, path: &str) -> Answer {
        self.cloud.send(ask(path, &self.cookie)).await
    }

    /// Asks for a change, as the cloud's own pages do.
    pub async fn change(&self, method: Method, path: &str, body: &Value) -> Answer {
        self.change_from(ORIGIN, method, path, body).await
    }

    /// Asks for a change, as a page of another origin may.
    pub async fn change_from(
        &self,
        origin: &str,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Answer {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::COOKIE, &self.cookie)
            .header(header::ORIGIN, origin)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()));
        self.cloud.send(request.unwrap()).await
    }

    /// Waits until the device `loke` is, or is not, online, and gives it.
    pub async fn wait_for_loke(&self, is_online: bool) -> Value {
        self.wait_for_device("loke", is_online).await
    }

    /// Waits until a device is, or is not, online, and gives it.
    pub async fn wait_for_device(&self, name: &str, is_online: bool) -> Value {
        let path = format!("/api/v1/devices/{name}");
        for _ in 0..1000 {
            let device = self.get(&path).await.json();
            if device["is_online"] == is_online {
                return device;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        panic!("the device is still not {is_online}");
    }

    /// Gets a new token's secret.
    pub async fn create_token(&self, project_id: Option<&str>) -> String {
        let new = json!({"title": "laptop", "project_id": project_id, "days": 1});
        let answer = self.change(Method::POST, "/api/v1/tokens", &new).await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        answer.json()["secret"].as_str().unwrap().to_owned()
    }
}

/// Opens a connection that tells of changes.
pub async fn watch(address: SocketAddr, cookie: &str) -> reqwest::Response {
    let url = format!("http://{address}/api/v1/events");
    let request = reqwest::Client::new().get(url).header("cookie", cookie);
    request.send().await.unwrap()
}

/// Reads the change that an event has.
pub fn read_change(event: &[u8]) -> Value {
    let text = std::str::from_utf8(event).unwrap();
    serde_json::from_str(text.trim().strip_prefix("data: ").unwrap()).unwrap()
}

/// Goes to a provider, and gives the address on the cloud that it sends the browser back to.
pub async fn visit(url: &str) -> String {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let answer = client.get(url).send().await.unwrap();
    let back: Url = answer.headers()["location"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    back.as_str().strip_prefix(ORIGIN).unwrap().to_owned()
}

/// The cookie that an answer sets, as a browser sends it back.
pub fn read_cookie(answer: &Answer, name: &str) -> String {
    let cookies = answer.headers.get_all(header::SET_COOKIE).iter();
    let mut texts = cookies.map(|value| value.to_str().unwrap());
    let cookie = texts
        .find(|text| text.starts_with(&format!("{name}=")))
        .unwrap();
    cookie.split(';').next().unwrap().to_owned()
}

pub fn ask(path: &str, cookie: &str) -> Request<Body> {
    Request::get(path)
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap()
}

/// Someone with a checked email, by the first part of it.
pub fn get_person(name: &str) -> Person {
    // A subject for each name.
    let subject = name
        .bytes()
        .fold(0, |sum, byte| sum * 256 + u64::from(byte));
    Person {
        subject,
        email: format!("{name}@example.com"),
        is_email_checked: Some(true),
    }
}
