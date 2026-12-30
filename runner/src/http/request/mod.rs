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

//! A request as the Python backend's framework sees it, and the reading of its body

pub(crate) mod body;
pub(crate) mod multipart;

use std::net::IpAddr;

use axum::body::Bytes;
use axum::http::{HeaderMap, HeaderValue, Method};

/// What the routes read of an HTTP request
pub(crate) struct Request {
    pub method: Method,
    /// the path with its escapes decoded
    pub path: String,
    /// the query as sent
    pub query: String,
    pub headers: HeaderMap,
    pub body: Bytes,
    /// the address it came from, a proxy's if one passed it on
    pub address: Option<IpAddr>,
}

impl Request {
    /// The first of the headers of the name
    pub fn header(&self, name: &str) -> Option<String> {
        self.headers.get(name).map(decode_latin1)
    }

    /// Every value of the query's parameter, in order
    pub fn query_all(&self, name: &str) -> Vec<String> {
        self.query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .filter_map(|pair| {
                let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                (decode_form_text(key) == name).then(|| decode_form_text(value))
            })
            .collect()
    }

    /// The last value of the query's parameter
    pub fn query_value(&self, name: &str) -> Option<String> {
        self.query_all(name).pop()
    }
}

/// The text of a query or a form, `+` standing for a space
pub(crate) fn decode_form_text(text: &str) -> String {
    percent_decode(&text.replace('+', " "))
}

/// The text with its `%xx` escapes decoded, what is not UTF-8 replaced
pub(crate) fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = bytes
            .get(at + 1..at + 3)
            .filter(|hex| bytes[at] == b'%' && hex.iter().all(u8::is_ascii_hexdigit))
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                decoded.push(byte);
                at += 3;
            }
            None => {
                decoded.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// A byte of a header is a character of latin-1
fn decode_latin1(value: &HeaderValue) -> String {
    value.as_bytes().iter().map(|byte| *byte as char).collect()
}
