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

//! The API's documentation: its committed OpenAPI schema and the pages that show it

use axum::http::StatusCode;

use crate::http::reply::{ApiError, Reply};
use crate::http::router::{Route, routes};
use crate::http::server::Api;

pub(super) const ROUTES: &[Route] = routes![
    GET | HEAD "/openapi.json" => openapi(api, prefix),
    GET | HEAD "/docs" => swagger(prefix),
    GET | HEAD "/docs/oauth2-redirect" => oauth2_redirect(),
    GET | HEAD "/redoc" => redoc(prefix),
];

/// The pages that show the schema
const SWAGGER: &str = include_str!("../../../openapi/docs.html");
const REDOC: &str = include_str!("../../../openapi/redoc.html");
const OAUTH2_REDIRECT: &str = include_str!("../../../openapi/oauth2-redirect.html");
const HTML: &str = "text/html; charset=utf-8";

/// The schema, naming the device's prefix as its server
async fn openapi(api: &Api, prefix: &str) -> Result<Reply, ApiError> {
    let schema = if prefix.is_empty() {
        api.openapi.schema.clone()
    } else {
        api.openapi.under(prefix)
    };
    Ok(Reply::json(StatusCode::OK, schema))
}

/// Swagger UI's page
async fn swagger(prefix: &str) -> Result<Reply, ApiError> {
    Ok(render_page(SWAGGER, prefix))
}

/// ReDoc's page
async fn redoc(prefix: &str) -> Result<Reply, ApiError> {
    Ok(render_page(REDOC, prefix))
}

/// The page Swagger UI's sign-in returns to
async fn oauth2_redirect() -> Result<Reply, ApiError> {
    Ok(Reply::new(StatusCode::OK, HTML, OAUTH2_REDIRECT))
}

/// The page, its links under the prefix
fn render_page(html: &str, prefix: &str) -> Reply {
    Reply::new(StatusCode::OK, HTML, html.replace("{root_path}", prefix))
}
