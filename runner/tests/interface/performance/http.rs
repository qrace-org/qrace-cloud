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

//! A bare HTTP/1.1 client over kept connections, so that what is timed is the server

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

/// A request written out in full, ready to send
pub type Wire = Vec<u8>;

/// Writes a request
pub fn request(method: &str, path: &str, headers: &[(String, String)], body: &[u8]) -> Wire {
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nhost: localhost\r\ncontent-length: {}\r\n",
        body.len()
    );
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    let mut wire = head.into_bytes();
    wire.extend_from_slice(body);
    wire
}

/// A kept connection to the server
pub struct Connection {
    stream: BufReader<TcpStream>,
}

impl Connection {
    /// A connection to the API on the port
    pub async fn open(port: u16) -> std::io::Result<Self> {
        let stream = TcpStream::connect(("127.0.0.1", port)).await?;
        stream.set_nodelay(true)?;
        Ok(Self {
            stream: BufReader::new(stream),
        })
    }

    /// Sends the request and reads the status and body of its answer
    pub async fn exchange(&mut self, request: &[u8]) -> (u16, Vec<u8>) {
        self.stream
            .get_mut()
            .write_all(request)
            .await
            .expect("a request sent");
        let mut status = 0;
        let mut length = 0;
        let mut line = String::new();
        loop {
            line.clear();
            self.stream.read_line(&mut line).await.expect("a header");
            let header = line.trim_end();
            if header.is_empty() {
                break;
            }
            if status == 0 {
                status = header
                    .split(' ')
                    .nth(1)
                    .and_then(|code| code.parse().ok())
                    .unwrap_or(0);
            } else if let Some((name, value)) = header.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().expect("a length");
            }
        }
        let mut body = vec![0; length];
        self.stream.read_exact(&mut body).await.expect("a body");
        (status, body)
    }
}

/// Sends the requests over so many connections, each the next one waiting; gives the
/// requests a second and each one's latency
pub async fn load(port: u16, requests: Vec<Wire>, connections: usize) -> (f64, Vec<Duration>) {
    let count = requests.len();
    let queue = Mutex::new(requests.into_iter());
    let next = || queue.lock().unwrap().next();
    let started = Instant::now();
    let workers = (0..connections).map(|_| async {
        let mut connection = Connection::open(port).await.expect("a connection");
        let mut latencies = Vec::new();
        while let Some(request) = next() {
            let sent = Instant::now();
            let (status, body) = connection.exchange(&request).await;
            latencies.push(sent.elapsed());
            assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
        }
        latencies
    });
    let latencies: Vec<Duration> = futures_util::future::join_all(workers)
        .await
        .into_iter()
        .flatten()
        .collect();
    (count as f64 / started.elapsed().as_secs_f64(), latencies)
}
