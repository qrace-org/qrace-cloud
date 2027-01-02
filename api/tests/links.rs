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

//! Links, whose other end is a runner that answers as each test says.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{State, WebSocketUpgrade};
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use qrace_cloud::services::devices::{Asker, CloudKey, DeviceError, DeviceKey, Links, Request};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};
use uuid::Uuid;

/// The runner's end of a link.
struct Runner(WebSocketStream<MaybeTlsStream<TcpStream>>);

struct Asked {
    head: Value,
    body: Vec<u8>,
}

impl Asked {
    fn id(&self) -> Uuid {
        self.head["id"].as_str().unwrap().parse().unwrap()
    }
}

impl Runner {
    /// Waits for a whole request.
    async fn read(&mut self) -> Asked {
        let mut asked = None;
        loop {
            match self.0.next().await.unwrap().unwrap() {
                Message::Text(text) => {
                    let head = serde_json::from_str(&text).unwrap();
                    let body = Vec::new();
                    asked = Some(Asked { head, body });
                }
                Message::Binary(bytes) if bytes.len() == 16 => return asked.unwrap(),
                Message::Binary(bytes) => asked.as_mut().unwrap().body.extend(&bytes[16..]),
                _ => {}
            }
        }
    }

    async fn send_head(&mut self, id: Uuid, status: u16) {
        let head = json!({"id": id, "status": status, "headers": {"x-loke": "yes"}});
        self.0.send(Message::text(head.to_string())).await.unwrap();
    }

    async fn send_piece(&mut self, id: Uuid, piece: &[u8]) {
        let message = [id.as_bytes(), piece].concat();
        self.0.send(Message::binary(message)).await.unwrap();
    }

    async fn answer(&mut self, id: Uuid, status: u16, body: &[u8]) {
        self.send_head(id, status).await;
        for piece in body.chunks(1000) {
            self.send_piece(id, piece).await;
        }
        self.send_piece(id, &[]).await;
    }
}

/// The links of a cloud, and what verifies its signatures.
async fn start() -> (Arc<Links>, DeviceKey, String) {
    let folder = tempfile::tempdir().unwrap();
    let key = CloudKey::read_or_make(&folder.path().join("key.pem")).unwrap();
    let public = DeviceKey::parse(key.public_pem()).unwrap();
    let links = Arc::new(Links::new(key));
    let keep = async |State(links): State<Arc<Links>>, upgrade: WebSocketUpgrade| {
        upgrade.on_upgrade(async move |socket| {
            links
                .keep("loke", None, socket, std::future::pending())
                .await;
        })
    };
    let router = Router::new()
        .route("/", get(keep))
        .with_state(links.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (links, public, url)
}

async fn connect(links: &Links, url: &str) -> Runner {
    let (socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    while !links.is_open("loke") {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    Runner(socket)
}

#[tokio::test]
async fn a_request_arrives_whole_and_signed_and_its_answer_comes_back() {
    let (links, key, url) = start().await;
    let mut runner = connect(&links, &url).await;
    let asker = Asker {
        user_id: "ada".to_owned(),
        is_admin: true,
        ..Asker::default()
    };
    let body = json!({"a long text": "a".repeat(200_000)});
    let request = Request::new("POST", "/bookings?a=b").with_json(&body);

    let (answer, asked) = tokio::join!(links.ask("loke", &asker, request), async {
        let asked = runner.read().await;
        let answer = serde_json::to_vec(&json!({"text": "b".repeat(5000)})).unwrap();
        runner.answer(asked.id(), 200, &answer).await;
        asked
    });

    assert_eq!(serde_json::from_slice::<Value>(&asked.body).unwrap(), body);
    assert_eq!(asked.head["path"], "/loke/bookings?a=b");
    let headers = &asked.head["headers"];
    let read = |name: &str| headers[name].as_str().unwrap().to_owned();
    assert_eq!(read("content-type"), "application/json");
    let signed = format!(
        "ada|{}|{}|True|POST|/loke/bookings",
        read("x-qrace-request-id"),
        read("x-qrace-timestamp")
    );
    assert!(key.verify(&signed, &read("x-qrace-signature")));
    let answer = answer.unwrap();
    assert_eq!(answer.headers["x-loke"], "yes");
    let text: Value = answer.read_json().await.unwrap();
    assert_eq!(text["text"].as_str().unwrap().len(), 5000);
}

#[tokio::test]
async fn answers_whose_pieces_are_mixed_go_to_those_who_asked() {
    let (links, _, url) = start().await;
    let mut runner = connect(&links, &url).await;
    let asker = Asker::default();
    let ask = async |path: &str| {
        let answer = links.ask("loke", &asker, Request::new("GET", path)).await;
        answer.unwrap().read_json::<String>().await.unwrap()
    };

    let (first, second, ()) = tokio::join!(ask("/first"), ask("/second"), async {
        let asked = [runner.read().await, runner.read().await];
        for one in &asked {
            runner.send_head(one.id(), 200).await;
        }
        for one in &asked {
            runner.send_piece(one.id(), b"\"").await;
        }
        for one in &asked {
            let path = one.head["path"].as_str().unwrap();
            let rest = format!("{path}\"");
            runner.send_piece(one.id(), rest.as_bytes()).await;
            runner.send_piece(one.id(), &[]).await;
        }
    });

    assert_eq!(
        (first.as_str(), second.as_str()),
        ("/loke/first", "/loke/second")
    );
}

#[tokio::test]
async fn what_a_device_refuses_is_told_with_its_reason() {
    let (links, _, url) = start().await;
    let mut runner = connect(&links, &url).await;
    let asker = Asker::default();

    let (answer, ()) = tokio::join!(links.ask("loke", &asker, Request::new("GET", "/")), async {
        let asked = runner.read().await;
        runner
            .answer(asked.id(), 409, b"{\"detail\": \"it is taken\"}")
            .await;
    });

    let error = answer.unwrap().read_success().await.unwrap_err();
    assert!(
        matches!(&error, DeviceError::Refused { status: 409, fault } if fault.message == "it is taken")
    );
}

#[tokio::test]
async fn an_answer_that_breaks_off_is_not_taken_for_whole() {
    let (links, _, url) = start().await;
    let mut runner = connect(&links, &url).await;
    let asker = Asker::default();

    let (answer, _) = tokio::join!(links.ask("loke", &asker, Request::new("GET", "/")), async {
        let asked = runner.read().await;
        runner.send_head(asked.id(), 200).await;
        runner.send_piece(asked.id(), b"a part").await;
        runner.0.close(None).await.unwrap();
    });

    let error = answer.unwrap().read_success().await.unwrap_err();
    assert!(matches!(error, DeviceError::Lost), "{error}");
    while links.is_open("loke") {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let error = links.ask("loke", &asker, Request::new("GET", "/")).await;
    assert_eq!(error.unwrap_err().to_string(), "loke is not available now");
}

#[tokio::test]
async fn the_newest_link_is_asked_and_the_older_one_when_it_ends() {
    let (links, _, url) = start().await;
    let mut old = connect(&links, &url).await;
    let mut new = connect(&links, &url).await;
    let ask = async || {
        let request = Request::new("GET", "/");
        let answer = links.ask("loke", &Asker::default(), request).await;
        answer.unwrap().status
    };
    // Until the second one is known too.
    tokio::time::sleep(Duration::from_millis(50)).await;

    let (first, ()) = tokio::join!(ask(), async {
        let asked = new.read().await;
        new.answer(asked.id(), 201, &[]).await;
    });
    new.0.close(None).await.unwrap();
    while new.0.next().await.is_some() {}
    let (second, ()) = tokio::join!(ask(), async {
        let asked = old.read().await;
        old.answer(asked.id(), 202, &[]).await;
    });

    assert_eq!((first, second), (201, 202));
}

#[tokio::test]
async fn an_answer_is_as_long_as_is_expected_and_no_longer() {
    let (links, _, url) = start().await;
    let mut runner = connect(&links, &url).await;
    let asker = Asker::default();

    for (max_length, is_read) in [(3000, true), (2999, false)] {
        let (answer, ()) =
            tokio::join!(links.ask("loke", &asker, Request::new("GET", "/")), async {
                let asked = runner.read().await;
                runner.answer(asked.id(), 200, &[0; 3000]).await;
            });
        let answer = answer.unwrap().with_max_length(max_length);
        assert_eq!(answer.read_success().await.is_ok(), is_read);
    }
}
