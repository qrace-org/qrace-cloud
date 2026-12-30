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

//! The JSON that a request carries.

use axum::Json;
use axum::extract::{FromRequest, Request};
use serde::de::DeserializeOwned;

use crate::error::ApiError;

/// The JSON of a request, whose faults are told as every error is.
#[derive(Debug)]
pub struct Body<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Body<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, ApiError> {
        match Json::from_request(request, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(error) => Err(ApiError::Rejected(error.status(), error.body_text())),
        }
    }
}

/// Refuses a text that is empty or longer than `max` letters.
pub fn check_length(name: &str, text: &str, max: usize) -> Result<(), ApiError> {
    if text.trim().is_empty() {
        return Err(ApiError::Invalid(format!("{name} has 1 to {max} letters")));
    }
    check_max_length(name, text, max)
}

/// Refuses a text that is longer than `max` letters, or has a character that no text has.
pub fn check_max_length(name: &str, text: &str, max: usize) -> Result<(), ApiError> {
    if text.chars().count() > max {
        return Err(ApiError::Invalid(format!(
            "{name} has at most {max} letters"
        )));
    }
    if text.contains('\0') {
        return Err(ApiError::Invalid(format!(
            "{name} has a character that is no letter"
        )));
    }
    Ok(())
}
