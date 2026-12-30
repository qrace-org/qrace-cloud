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

//! The cookies that a browser keeps.

use axum::http::{HeaderMap, HeaderValue, header};
use chrono::TimeDelta;
use url::Url;

/// Holds the secret of a session.
pub const SESSION: &str = "qrace-session";
/// Holds the state of a login that has begun.
pub const LOGIN: &str = "qrace-login";

/// How a cloud's cookies are written.
#[derive(Debug, Clone, Copy)]
pub struct Cookies {
    is_encrypted: bool,
}

impl Cookies {
    /// The cookies of a cloud at this address.
    pub fn new(url: &Url) -> Self {
        Self {
            is_encrypted: url.scheme() == "https",
        }
    }

    /// What a cookie is called. With `__Host-`, a browser takes it from this very host only, and encrypted.
    pub fn name(self, name: &str) -> String {
        if self.is_encrypted {
            format!("__Host-{name}")
        } else {
            name.to_owned()
        }
    }

    /// Has a browser keep a secret, which no script of a page can read.
    pub fn set(self, name: &str, secret: &str, lifetime: TimeDelta) -> HeaderValue {
        let secure = if self.is_encrypted { "; Secure" } else { "" };
        let seconds = lifetime.num_seconds();
        // Lax, as the browser has to send it when a provider sends it back here.
        let text = format!(
            "{}={secret}; Path=/; HttpOnly; SameSite=Lax; Max-Age={seconds}{secure}",
            self.name(name)
        );
        HeaderValue::from_str(&text).expect("a secret has letters that a header may have")
    }

    /// Has a browser forget a secret.
    pub fn remove(self, name: &str) -> HeaderValue {
        self.set(name, "", TimeDelta::zero())
    }
}

/// What a browser sends of a cookie.
pub fn find_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(found, _)| *found == name)
        .map(|(_, secret)| secret.to_owned())
}
