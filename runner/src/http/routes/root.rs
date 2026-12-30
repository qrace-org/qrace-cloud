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

//! The health of the API

use crate::http::reply::{ApiError, Reply, plain};
use crate::http::router::{Route, routes};

pub(super) const ROUTES: &[Route] = routes![
    GET "/health" => health(),
];

/// That the API answers
#[derive(serde::Serialize)]
struct Health {
    status: &'static str,
}

/// Says that the API is up
async fn health() -> Result<Reply, ApiError> {
    plain(&Health { status: "ok" })
}
