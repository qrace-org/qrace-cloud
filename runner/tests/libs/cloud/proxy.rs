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

//! The websocket to the cloud through an HTTP proxy, a local one

use std::sync::{Arc, Mutex};

use qrace_runner::libs::cloud::{
    CloudClient, CloudClientOptions, CloudError, DeviceEvent, EventData, Proxies, SwitchData,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional};
use tokio::net::{TcpListener, TcpStream};

use crate::utils::cloud::{MockCloud, private_key};

/// A proxy that tunnels every CONNECT to the server it names, unless it answers with
/// another status, and keeps the requests
async fn start_proxy(status: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address").to_string();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let kept = requests.clone();
    tokio::spawn(async move {
        while let Ok((mut client, _)) = listener.accept().await {
            let kept = kept.clone();
            tokio::spawn(async move {
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let Ok(byte) = client.read_u8().await else {
                        return;
                    };
                    request.push(byte);
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                let target = request.split(' ').nth(1).unwrap_or_default().to_owned();
                kept.lock().unwrap().push(request);
                let answer = format!("HTTP/1.1 {status}\r\n\r\n");
                if client.write_all(answer.as_bytes()).await.is_err() || !status.starts_with('2') {
                    return;
                }
                let Ok(mut server) = TcpStream::connect(&target).await else {
                    return;
                };
                let _ = copy_bidirectional(&mut client, &mut server).await;
            });
        }
    });
    (address, requests)
}

/// A client of the mock cloud, given these proxy variables
fn client(cloud: &MockCloud, variables: &[(&str, &str)]) -> CloudClient {
    let proxies = Proxies::from_vars(
        variables
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
    );
    CloudClient::new(
        format!("{}/devices/ws/loke", cloud.url),
        "loke",
        private_key("private-runner-key.pem"),
        CloudClientOptions {
            response_timeout: 1.0,
            max_reconnections: Some(1),
            max_reconnection_delay: 0.0,
            proxies: Some(proxies),
            ..CloudClientOptions::default()
        },
    )
}

/// Sends an event, and gets its id once the cloud has taken it
async fn send(client: &CloudClient) -> Result<String, CloudError> {
    let event = DeviceEvent::new(EventData::SwitchedOn(SwitchData {
        date: chrono::Utc::now(),
    }));
    client
        .send_event_json(&event.id, &event.to_json().unwrap(), "", None)
        .await
        .map(|_| event.id)
}

#[tokio::test]
async fn an_event_is_sent_through_the_environments_proxy() {
    let cloud = MockCloud::start().await;
    let (proxy, requests) = start_proxy("200 Connection established").await;
    let server = cloud.url.trim_start_matches("ws://").to_owned();

    for variable in ["http_proxy", "HTTPS_PROXY", "ws_proxy"] {
        let address = format!("http://user:secret@{proxy}");
        let id = send(&client(&cloud, &[(variable, &address)]))
            .await
            .unwrap();

        assert_eq!(cloud.sent_ids().last(), Some(&id), "{variable}");
    }

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    assert!(requests[0].starts_with(&format!("CONNECT {server} HTTP/1.1\r\nHost: {server}\r\n")));
    // user:secret
    assert!(requests[0].contains("Proxy-Authorization: Basic dXNlcjpzZWNyZXQ=\r\n"));
}

#[tokio::test]
async fn a_host_of_no_proxy_is_reached_directly() {
    let cloud = MockCloud::start().await;
    let (proxy, requests) = start_proxy("200 OK").await;
    let address = format!("http://{proxy}");

    let variables = [("https_proxy", address.as_str()), ("no_proxy", "127.0.0.1")];
    send(&client(&cloud, &variables)).await.unwrap();

    assert!(requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn all_proxy_is_not_read() {
    let cloud = MockCloud::start().await;
    let (proxy, requests) = start_proxy("200 OK").await;

    send(&client(
        &cloud,
        &[("all_proxy", &format!("http://{proxy}"))],
    ))
    .await
    .unwrap();

    assert!(requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_proxy_that_refuses_is_an_error() {
    let cloud = MockCloud::start().await;
    let (proxy, requests) = start_proxy("407 Proxy Authentication Required").await;

    let error = send(&client(
        &cloud,
        &[("https_proxy", &format!("http://{proxy}"))],
    ))
    .await
    .unwrap_err();

    assert!(matches!(error, CloudError::Timeout(text) if text.contains("attempts")));
    assert!(!requests.lock().unwrap().is_empty());
    assert!(cloud.sent_ids().is_empty());
}

#[tokio::test]
async fn a_socks_proxy_is_refused() {
    let cloud = MockCloud::start().await;

    let error = send(&client(&cloud, &[("socks_proxy", "socks5h://127.0.0.1:1")]))
        .await
        .unwrap_err();

    assert!(matches!(error, CloudError::Timeout(text) if text.contains("attempts")));
    assert!(cloud.sent_ids().is_empty());
}
