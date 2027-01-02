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

//! Who sends a request.

use std::fmt;
use std::sync::Arc;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, header};
use uuid::Uuid;

use super::Shared;
use super::cookies::{SESSION, find_cookie};
use crate::error::ApiError;
use crate::services::accounts::User;
use crate::services::devices::Asker;

const SAFE_METHODS: [Method; 3] = [Method::GET, Method::HEAD, Method::OPTIONS];

/// A user, in their browser or by a program with any of their tokens.
#[derive(Debug, Clone)]
pub struct SignedIn {
    pub user: User,
    /// The project that their token is for, if it is for one.
    pub project_id: Option<String>,
    /// Their token, if it is for a project.
    pub token: Option<ProjectToken>,
    /// That of their browser, if they are in one that is signed in.
    pub session: Option<Secret>,
}

/// A token that is for a project, which opens that if it is encrypted.
#[derive(Debug, Clone)]
pub struct ProjectToken {
    pub id: String,
    pub secret: Secret,
}

/// A user, in their browser or by a program with a token that is for no project.
#[derive(Debug, Clone)]
pub struct Caller {
    pub user: User,
    /// That of their browser, if they are in one that is signed in.
    pub session: Option<Secret>,
}

/// What a browser or a program shows, which also opens the keys of its user or token. It is not in what is printed for who looks for a fault.
#[derive(Clone)]
pub struct Secret(String);

/// A user who may do everything.
#[derive(Debug, Clone)]
pub struct Admin(pub User);

/// A user in their browser.
#[derive(Debug, Clone)]
pub struct Browser(pub User);

/// Someone in a browser, and not a program, with the secret that the browser shows.
#[derive(Clone)]
pub struct BrowserSession {
    pub user: User,
    pub secret: String,
}

impl Secret {
    /// The secret itself.
    pub fn show(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret")
    }
}

impl SignedIn {
    /// Whether they are an administrator, and not a program with the token of a project, which does not act as one.
    pub fn acts_as_admin(&self) -> bool {
        self.user.is_admin && self.project_id.is_none()
    }

    /// The user, as a device is told of them.
    pub fn to_asker(&self) -> Asker {
        Asker {
            user_id: self.user.id.clone(),
            is_admin: self.acts_as_admin(),
            is_calibrator: false,
        }
    }
}

impl From<Caller> for SignedIn {
    fn from(caller: Caller) -> Self {
        Self {
            user: caller.user,
            project_id: None,
            token: None,
            session: caller.session,
        }
    }
}

impl From<BrowserSession> for SignedIn {
    fn from(browser: BrowserSession) -> Self {
        Self {
            user: browser.user,
            project_id: None,
            token: None,
            session: Some(Secret(browser.secret)),
        }
    }
}

impl From<Admin> for SignedIn {
    fn from(Admin(user): Admin) -> Self {
        Self {
            user,
            project_id: None,
            token: None,
            session: None,
        }
    }
}

impl FromRequestParts<Arc<Shared>> for SignedIn {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, shared: &Arc<Shared>) -> Result<Self, ApiError> {
        if let Some(secret) = find_token(&parts.headers) {
            let owner = shared
                .tokens
                .find_owner(secret)
                .await?
                .ok_or(ApiError::Unknown)?;
            let token = owner.project_id.is_some().then(|| ProjectToken {
                id: owner.token_id,
                secret: Secret(secret.to_owned()),
            });
            return Ok(Self {
                user: owner.user,
                project_id: owner.project_id,
                token,
                session: None,
            });
        }
        let secret =
            find_cookie(&parts.headers, &shared.cookies.name(SESSION)).ok_or(ApiError::Unknown)?;
        check_origin(parts, shared)?;
        let user = shared
            .sessions
            .find_user(&secret)
            .await?
            .ok_or(ApiError::Unknown)?;
        Ok(Self {
            user,
            project_id: None,
            token: None,
            session: Some(Secret(secret)),
        })
    }
}

impl FromRequestParts<Arc<Shared>> for Caller {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, shared: &Arc<Shared>) -> Result<Self, ApiError> {
        let signed_in = SignedIn::from_request_parts(parts, shared).await?;
        if signed_in.project_id.is_some() {
            let message =
                "this token is for the jobs of a project: ask with one that is for no project";
            return Err(ApiError::Forbidden(message.to_owned()));
        }
        Ok(Self {
            user: signed_in.user,
            session: signed_in.session,
        })
    }
}

impl FromRequestParts<Arc<Shared>> for Admin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, shared: &Arc<Shared>) -> Result<Self, ApiError> {
        let caller = Caller::from_request_parts(parts, shared).await?;
        if !caller.user.is_admin {
            return Err(ApiError::Forbidden(
                "only an administrator may do that".to_owned(),
            ));
        }
        Ok(Self(caller.user))
    }
}

impl FromRequestParts<Arc<Shared>> for Browser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, shared: &Arc<Shared>) -> Result<Self, ApiError> {
        let caller = Caller::from_request_parts(parts, shared).await?;
        if caller.session.is_none() {
            return Err(ApiError::Forbidden(
                "a token may not do that: sign in with a browser".to_owned(),
            ));
        }
        Ok(Self(caller.user))
    }
}

impl FromRequestParts<Arc<Shared>> for BrowserSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, shared: &Arc<Shared>) -> Result<Self, ApiError> {
        let Browser(user) = Browser::from_request_parts(parts, shared).await?;
        let secret =
            find_cookie(&parts.headers, &shared.cookies.name(SESSION)).ok_or(ApiError::Unknown)?;
        Ok(Self { user, secret })
    }
}

/// The token that a program shows.
pub fn find_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// Reads an id in a path. Something else names nothing, and is not to be passed on to a device.
pub fn read_id(id: &str, what: &'static str) -> Result<Uuid, ApiError> {
    id.parse().map_err(|_| ApiError::NotFound(what))
}

/// Refuses a change that a page of another site has the browser ask for, which sends the cookie along.
fn check_origin(parts: &Parts, shared: &Shared) -> Result<(), ApiError> {
    if SAFE_METHODS.contains(&parts.method) {
        return Ok(());
    }
    let own = shared.config.server.url.origin().ascii_serialization();
    match parts.headers.get(header::ORIGIN) {
        Some(origin) if origin.as_bytes() == own.as_bytes() => Ok(()),
        _ => Err(ApiError::Forbidden(format!(
            "a browser may ask for a change from {own} only"
        ))),
    }
}
