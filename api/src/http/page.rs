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

//! Long lists, given in parts.

use axum::extract::{FromRequestParts, Query};
use axum::http::request::Parts;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::ApiError;

const MAX_LIMIT: i64 = 200;

/// Which part of a list.
#[derive(Debug, Clone, Copy, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Part {
    /// How many to leave out at the start.
    #[serde(default)]
    #[param(minimum = 0, default = 0)]
    pub skip: i64,
    /// How many to give.
    #[serde(default = "get_default_limit")]
    #[param(minimum = 1, maximum = 200, default = 50)]
    pub limit: i64,
}

/// A part of a list.
#[derive(Debug, Serialize, ToSchema)]
pub struct Page<T> {
    pub skip: i64,
    pub limit: i64,
    /// Fewer than `limit` at the end of the list.
    pub data: Vec<T>,
}

impl Part {
    /// The page of what was found.
    pub fn hold<T, U: From<T>>(self, found: Vec<T>) -> Page<U> {
        Page {
            skip: self.skip,
            limit: self.limit,
            data: found.into_iter().map(U::from).collect(),
        }
    }
}

impl Part {
    /// The page of a list that is held whole.
    pub fn cut<T>(self, all: Vec<T>) -> Page<T> {
        let skip = usize::try_from(self.skip).unwrap_or(usize::MAX);
        let limit = usize::try_from(self.limit).unwrap_or_default();
        self.hold(all.into_iter().skip(skip).take(limit).collect())
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Part {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        let Query(part) = Query::<Self>::from_request_parts(parts, state)
            .await
            .map_err(|error| ApiError::Invalid(error.body_text()))?;
        if part.skip < 0 || !(1..=MAX_LIMIT).contains(&part.limit) {
            return Err(ApiError::Invalid(format!(
                "skip is at least 0, and limit from 1 to {MAX_LIMIT}"
            )));
        }
        Ok(part)
    }
}

/// How many a page has if nobody says.
fn get_default_limit() -> i64 {
    50
}
