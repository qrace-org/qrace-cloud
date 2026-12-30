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

//! A request's body and query, read and checked as FastAPI reads and checks them

use indexmap::IndexMap;
use qrace_backend_validation::json::{self, Dialect, Json};
use qrace_backend_validation::values::{Coerced, Detail, to_str};

use crate::http::reply::{ApiError, bad_request};
use crate::http::request::Request;

/// Where pydantic says an error of the body is
const BODY: &str = "body";

/// The value of the body: none if there is none, its text if it does not call itself JSON
///
/// This is read before who the request is from is checked, so it refuses on its own.
pub(crate) fn read(request: &Request) -> Result<Option<Json>, ApiError> {
    let body = &request.body[..];
    if body.is_empty() {
        return Ok(None);
    }
    let content_type = request.header("content-type").unwrap_or_default();
    if !is_json_type(&content_type) {
        return Ok(Some(Json::Str(String::from_utf8_lossy(body).into_owned())));
    }
    let unreadable = || bad_request("There was an error parsing the body");
    let body = body.strip_prefix(b"\xef\xbb\xbf").unwrap_or(body);
    let text = std::str::from_utf8(body).map_err(|_| unreadable())?;
    match json::parse(body, Dialect::Python) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.is_too_deep() => Err(unreadable()),
        Err(error) => Err(get_decode_error(text, &error)),
    }
}

/// The fields of a body that must be an object, and the errors of those read
pub(crate) struct Fields {
    object: IndexMap<String, Json>,
    pub errors: Vec<Detail>,
}

impl Fields {
    /// The fields of the body, refused if it is no object
    pub fn of(value: Option<Json>) -> Result<Self, ApiError> {
        let detail = match value {
            Some(Json::Object(object)) => {
                return Ok(Self {
                    object,
                    errors: Vec::new(),
                });
            }
            Some(value) => Detail::new(
                "model_attributes_type",
                &[BODY],
                "Input should be a valid dictionary or object to extract fields from",
                value,
            ),
            None => Detail::missing(&[BODY], Json::Null),
        };
        Err(ApiError::Validation(vec![detail]))
    }

    /// The field, read; the body must have it
    pub fn required<T>(&mut self, name: &str, read: impl FnOnce(&Json) -> Coerced<T>) -> Option<T> {
        if !self.object.contains_key(name) {
            let input = Json::Object(self.object.clone());
            self.errors.push(Detail::missing(&[BODY, name], input));
            return None;
        }
        self.given(name, read)
    }

    /// The field, if the body has it
    pub fn given<T>(&mut self, name: &str, read: impl FnOnce(&Json) -> Coerced<T>) -> Option<T> {
        let value = self.object.get(name)?;
        match read(value) {
            Ok(value) => Some(value),
            Err(refusal) => {
                self.errors.push(refusal.at(&[BODY, name], value.clone()));
                None
            }
        }
    }

    /// The field as sent, or null
    pub fn value(&self, name: &str) -> Json {
        self.object.get(name).cloned().unwrap_or(Json::Null)
    }

    /// A required field that is a string
    pub fn text(&mut self, name: &str) -> Option<String> {
        self.required(name, to_str)
    }

    /// Refuses the body if a field of it was refused
    pub fn finish(self) -> Result<(), ApiError> {
        refuse_errors(self.errors)
    }
}

/// A route's query, and the errors of the parameters read
pub(crate) struct Query<'r> {
    request: &'r Request,
    pub errors: Vec<Detail>,
}

impl<'r> Query<'r> {
    /// The query of the request, none of it read yet
    pub fn of(request: &'r Request) -> Self {
        Self {
            request,
            errors: Vec::new(),
        }
    }

    /// The parameter, read, if the query has it
    pub fn read<T>(&mut self, name: &str, read: impl FnOnce(&Json) -> Coerced<T>) -> Option<T> {
        let value = Json::Str(self.request.query_value(name)?);
        match read(&value) {
            Ok(value) => Some(value),
            Err(refusal) => {
                self.errors.push(refusal.at(&["query", name], value));
                None
            }
        }
    }

    /// Refuses the query if a parameter of it was refused
    pub fn finish(self) -> Result<(), ApiError> {
        refuse_errors(self.errors)
    }
}

/// Whether a content type calls the body JSON
fn is_json_type(content_type: &str) -> bool {
    let media = content_type.split(';').next().unwrap_or_default().trim();
    let media = media.to_ascii_lowercase();
    media.split_once('/').is_some_and(|(kind, subtype)| {
        kind == "application" && (subtype == "json" || subtype.ends_with("+json"))
    })
}

/// FastAPI's error of a body that is not the JSON it calls itself
fn get_decode_error(text: &str, error: &json::JsonError) -> ApiError {
    // Python counts characters
    let position = text
        .char_indices()
        .take_while(|(at, _)| *at < error.position)
        .count();
    let detail = Detail {
        kind: "json_invalid",
        loc: vec![Json::Str(BODY.to_owned()), Json::Int(position.to_string())],
        message: "JSON decode error".to_owned(),
        input: Json::Object(IndexMap::new()),
        context: None,
    }
    .with_context("error", Json::Str(error.message.to_owned()));
    ApiError::Validation(vec![detail])
}

/// Refuses a request of which anything was refused
fn refuse_errors(errors: Vec<Detail>) -> Result<(), ApiError> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApiError::Validation(errors))
    }
}
