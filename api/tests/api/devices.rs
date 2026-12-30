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

//! Devices, as their runners tell of them and people see them.

use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Error;

use crate::utils::browser::SharedCloud;
use crate::utils::runner::{Socket, describe_device};

const LOKE: &str = "/api/v1/devices/loke";

#[tokio::test]
async fn a_device_is_what_its_runner_tells_and_online_while_it_has_a_link() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let ada = shared.sign_in("ada").await;
    let silent = ada.get(LOKE).await.json();
    assert_eq!(
        (&silent["is_online"], &silent["number_of_qubits"]),
        (&json!(false), &json!(0))
    );

    let mut events = Socket::open(address, "ws", "loke").await.unwrap();
    let reply = events.tell("initialized", describe_device("loke")).await;
    assert_eq!(reply["status"], "success");
    let before = ada.get(LOKE).await;
    // A strict reader takes no field twice, and the runner has a word for this one too.
    assert_eq!(before.body.matches("\"is_online\"").count(), 1);
    let before = before.json();
    let link = Socket::open(address, "links", "loke").await.unwrap();
    let linked = ada.wait_for_loke(true).await;
    link.close().await;
    let after = ada.wait_for_loke(false).await;

    assert_eq!(
        (&before["is_online"], &before["last_online"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(linked["number_of_qubits"], 2);
    assert_eq!(linked["what_a_later_runner_tells"], 7);
    assert_eq!(linked["last_online"], Value::Null);
    assert!(after["last_online"].is_string(), "{after}");
}

#[tokio::test]
async fn a_device_that_is_switched_off_is_offline_whatever_comes_first() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let ada = shared.sign_in("ada").await;
    let _link = Socket::open(address, "links", "loke").await.unwrap();
    let mut events = Socket::open(address, "ws", "loke").await.unwrap();

    let date = json!({"date": "2027-01-01T00:00:00Z"});
    events.tell("switched_off", date.clone()).await;
    events.tell("initialized", describe_device("loke")).await;
    let off = ada.get(LOKE).await.json();
    events.tell("switched_on", date).await;
    let on = ada.get(LOKE).await.json();

    assert_eq!(
        (&off["is_online"], &off["is_switched_off"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(
        (&on["is_online"], &on["is_switched_off"]),
        (&json!(true), &json!(false))
    );
}

#[tokio::test]
async fn a_program_with_any_token_reads_the_devices_and_calibrations() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let ada = shared.sign_in("ada").await;
    let project = ada.get("/api/v1/projects").await.json()["data"][0]["id"].clone();
    let token = ada.create_token(project.as_str()).await;
    let calibration = json!({
        "name": "loke", "version": "1.2.3", "last_calibrated": "2027-01-01T00:00:00Z",
        "qubits": [
            {"name": "q1", "id": 1, "pulse_type": {"value": "DRAG", "unit": "", "date": null}, "later": 7},
            {"name": "q0", "frequency": {"value": 4.5e9, "unit": "Hz", "date": null}, "index": null},
        ],
        "discriminators": {"lda": {}},
    });
    let mut events = Socket::open(address, "ws", "loke").await.unwrap();
    events.tell("initialized", describe_device("loke")).await;
    let reply = events.tell("recalibrated", calibration.clone()).await;
    assert_eq!(reply["status"], "success");

    let devices = shared.cloud.get_with(&token, "/api/v1/devices/").await;
    let read = shared
        .cloud
        .get_with(&token, "/api/v1/calibrations/loke")
        .await;

    let device = devices.json()["data"][0].clone();
    assert_eq!(device["name"], "loke");
    assert_eq!(device["qubit_ids"], json!(["q0", "q1"]));
    assert_eq!(read.json()["qubits"], calibration["qubits"]);
    assert_eq!(read.json()["discriminators"], json!({"lda": {}}));
}

#[tokio::test]
async fn an_event_that_makes_no_sense_is_refused_and_the_next_is_taken() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let mut events = Socket::open(address, "ws", "loke").await.unwrap();

    let of_another = events.tell("initialized", describe_device("thor")).await;
    let unknown = events.tell("exploded", json!({})).await;
    let empty = events.tell("initialized", json!({})).await;
    let no_event = events.send("no event").await;
    let good = events.tell("initialized", describe_device("loke")).await;

    for refused in [of_another, unknown, empty, no_event] {
        assert_eq!(refused["status"], "error", "{refused}");
        assert!(refused["detail"].is_string(), "{refused}");
    }
    assert_eq!(good["status"], "success");
}

#[tokio::test]
async fn nobody_else_opens_a_connection_for_a_device() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;

    for kind in ["ws", "links"] {
        // The key is another's.
        let Err(Error::Http(answer)) = Socket::open(address, kind, "thor").await.map(|_| ()) else {
            panic!("a runner without a device got a connection");
        };
        assert_eq!(answer.status(), 403);

        let unsigned = format!("ws://{address}/api/v1/devices/{kind}/loke");
        assert!(tokio_tungstenite::connect_async(unsigned).await.is_err());
    }
}

#[tokio::test]
async fn a_runner_of_any_version_gets_a_link_and_hears_the_version_of_the_cloud() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;
    let address = shared.cloud.serve().await;
    let ada = shared.sign_in("ada").await;

    for runner in [env!("CARGO_PKG_VERSION"), "2026.12.0", "none"] {
        let (link, cloud) = Socket::open_link_as(address, "loke", runner).await;
        let mut events = Socket::open(address, "ws", "loke").await.unwrap();
        events.tell("initialized", describe_device("loke")).await;

        assert_eq!(cloud, env!("CARGO_PKG_VERSION"));
        ada.wait_for_loke(true).await;
        let device = ada.get("/api/v1/devices/loke").await.json();
        assert_eq!(device["runner_version"], runner);
        link.close().await;
        ada.wait_for_loke(false).await;
    }
}

#[tokio::test]
async fn anyone_may_read_the_public_key() {
    let shared = SharedCloud::start_with_devices("", &["loke"]).await;

    let answer = shared.cloud.get("/api/v1/public-key").await;

    assert_eq!(answer.body, include_str!("../fixtures/cloud.pem"));
}
