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

//! Which route answers a request: the routes the files of `routes/` declare, matched in the
//! order the Python backend declares them

use std::future::Future;
use std::pin::Pin;

use axum::http::Method;

use crate::http::device::Device;
use crate::http::reply::{ApiError, Reply};
use crate::http::request::Request;
use crate::http::routes::TABLES;
use crate::http::server::Api;

/// What a route's handler may take
// it only borrows, for `'c`, the time one request is being answered
pub(crate) struct Call<'c> {
    pub api: &'c Api,
    pub device: &'c Device,
    /// the path's prefix that names the device, empty for the default device
    pub prefix: &'c str,
    /// the path's parameter, empty if the route has none
    pub parameter: &'c str,
    pub request: &'c Request,
}

// what a handler returns: each `async fn` has its own unnameable future type, so they are
// boxed (`Box<dyn Future>`) to share one; `Pin` is what `.await` asks of a boxed future, and
// `Send` lets it move between the server's threads
pub(crate) type Answer<'c> = Pin<Box<dyn Future<Output = Result<Reply, ApiError>> + Send + 'c>>;

/// A route: its methods, its path, a segment in braces being its parameter, and its handler
pub(crate) struct Route {
    pub methods: &'static [Method],
    pub path: &'static str,
    // a plain function, which takes a call borrowed for any length of time (`for<'c>`)
    pub handle: for<'c> fn(&'c Call<'c>) -> Answer<'c>,
}

/// The routes of a file of `routes/`, each written `GET "/jobs/{job_id}" => view_one(device,
/// request, job_id)`: its methods, its path and the handler it calls with what of the
/// [`Call`] it names, a name other than `api`, `device`, `prefix` and `request` being
/// the path's parameter
macro_rules! routes {
    ($($($method:ident)|+ $path:literal => $handler:ident($($argument:ident),*)),* $(,)?) => {
        &[$($crate::http::router::Route {
            methods: &[$(axum::http::Method::$method),+],
            path: $path,
            handle: |call| {
                let _ = call;
                Box::pin($handler($($crate::http::router::argument!(call, $argument)),*))
            },
        }),*]
    };
}

macro_rules! argument {
    ($call:ident, api) => {
        $call.api
    };
    ($call:ident, device) => {
        $call.device
    };
    ($call:ident, prefix) => {
        $call.prefix
    };
    ($call:ident, request) => {
        $call.request
    };
    ($call:ident, $parameter:ident) => {
        $call.parameter
    };
}

pub(crate) use {argument, routes};

/// What the routes make of a request's method and path
pub(crate) enum Matched<'p> {
    Route(&'static Route, &'p str),
    /// the methods of the first route of the path
    WrongMethod(String),
    None,
}

/// The route that answers the method on the path, or why none does
pub(crate) fn find<'p>(method: &Method, path: &'p str) -> Matched<'p> {
    let mut wrong_method = None;
    for route in iter_routes() {
        let Some(parameter) = match_path(route, path) else {
            continue;
        };
        if route.methods.contains(method) {
            return Matched::Route(route, parameter);
        }
        wrong_method.get_or_insert_with(|| list_methods(route));
    }
    match wrong_method {
        Some(allowed) => Matched::WrongMethod(allowed),
        None => Matched::None,
    }
}

/// Whether any route has the path
pub(crate) fn has_path(path: &str) -> bool {
    iter_routes().any(|route| match_path(route, path).is_some())
}

/// Every route, in the order they are matched in
fn iter_routes() -> impl Iterator<Item = &'static Route> {
    TABLES.iter().flat_map(|table| table.iter())
}

/// The route's parameter, empty if it has none, if the path is the route's
fn match_path<'p>(route: &Route, path: &'p str) -> Option<&'p str> {
    let mut segments = path.split('/');
    let mut parameter = "";
    for expected in route.path.split('/') {
        let segment = segments.next()?;
        if expected.starts_with('{') && !segment.is_empty() {
            parameter = segment;
        } else if expected != segment {
            return None;
        }
    }
    segments.next().is_none().then_some(parameter)
}

/// The methods of the route, as an `allow` header writes them
fn list_methods(route: &Route) -> String {
    let methods: Vec<&str> = route.methods.iter().map(Method::as_str).collect();
    methods.join(", ")
}
