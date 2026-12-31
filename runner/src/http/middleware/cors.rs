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

//! Cross-origin requests, answered as Starlette's CORS middleware answers them

use axum::http::{Method, StatusCode};

use crate::http::reply::Reply;
use crate::http::request::Request;

/// The methods an origin may use
const METHODS: &str = "DELETE, GET, HEAD, OPTIONS, PATCH, POST, PUT, QUERY";

/// The origins that may read the API's answers, with credentials, any method and header
pub(crate) struct Cors {
    origins: Vec<String>,
}

impl Cors {
    /// None where no device names an origin
    pub fn new(mut origins: Vec<String>) -> Option<Self> {
        origins.sort();
        origins.dedup();
        (!origins.is_empty()).then_some(Self { origins })
    }

    /// Whether the origin may read the API's answers
    fn is_allowed(&self, origin: &str) -> bool {
        self.origins
            .iter()
            .any(|allowed| allowed == "*" || allowed == origin)
    }

    /// The answer to a preflight, if the request is one
    pub fn preflight(&self, request: &Request) -> Option<Reply> {
        if request.method != Method::OPTIONS {
            return None;
        }
        let origin = request.header("origin")?;
        let method = request.header("access-control-request-method")?;
        let failures = self.list_refused_parts(request, &origin, &method);
        let mut reply = get_preflight_reply(&failures);
        for (name, value) in self.list_preflight_headers(request, origin) {
            reply = reply.header(name, value);
        }
        Some(reply)
    }

    /// What of the request a preflight asks about is not allowed
    fn list_refused_parts(
        &self,
        request: &Request,
        origin: &str,
        method: &str,
    ) -> Vec<&'static str> {
        let mut failures = Vec::new();
        if !self.is_allowed(origin) {
            failures.push("origin");
        }
        if !METHODS.split(", ").any(|allowed| allowed == method) {
            failures.push("method");
        }
        if request
            .header("access-control-request-private-network")
            .is_some()
        {
            failures.push("private-network");
        }
        failures
    }

    /// The headers of the answer to a preflight
    fn list_preflight_headers(
        &self,
        request: &Request,
        origin: String,
    ) -> Vec<(&'static str, String)> {
        let mut headers = vec![
            (
                "vary",
                "Origin, Access-Control-Request-Method, Access-Control-Request-Headers, \
                 Access-Control-Request-Private-Network"
                    .to_owned(),
            ),
            ("access-control-allow-methods", METHODS.to_owned()),
            ("access-control-max-age", "600".to_owned()),
            ("access-control-allow-credentials", "true".to_owned()),
        ];
        if self.is_allowed(&origin) {
            headers.push(("access-control-allow-origin", origin));
        }
        if let Some(requested) = request.header("access-control-request-headers") {
            headers.push(("access-control-allow-headers", requested));
        }
        headers
    }

    /// Adds to the answer to a request what lets its origin read it
    pub fn apply(&self, request: &Request, reply: Reply) -> Reply {
        let Some(origin) = request.header("origin") else {
            return reply.header("vary", "Origin");
        };
        let reply = reply.header("access-control-allow-credentials", "true");
        if self.is_allowed(&origin) {
            reply
                .header("access-control-allow-origin", origin)
                .header("vary", "Origin")
        } else {
            reply.header("vary", "Origin")
        }
    }
}

/// The answer to a preflight, which refuses it if anything of it is not allowed
fn get_preflight_reply(failures: &[&str]) -> Reply {
    if failures.is_empty() {
        return Reply::text(StatusCode::OK, "OK");
    }
    let failures = failures.join(", ");
    Reply::text(
        StatusCode::BAD_REQUEST,
        format!("Disallowed CORS {failures}"),
    )
}
