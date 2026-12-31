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

//! Signing in and out.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse, Redirect, Response};
use chrono::TimeDelta;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::Shared;
use super::caller::Browser;
use super::cookies::{LOGIN, SESSION, find_cookie};
use crate::error::{ApiError, ErrorBody};
use crate::services::accounts::AccountError;
use crate::services::accounts::login::Return;

/// How long a browser keeps the state of a login. The cloud decides whether it is still good.
const LOGIN_LIFETIME: TimeDelta = TimeDelta::minutes(15);

/// The longest address that a login may lead to. The cloud keeps it for whoever asks, signed in or not.
const MAX_ADDRESS_LENGTH: usize = 2000;

/// The page on which people sign in, if the cloud serves pages.
const LOGIN_PAGE: &str = "/login";

/// Why nobody was signed in, as the page is told in `error` of its address.
#[derive(Debug, Clone, Copy)]
enum LoginFault {
    /// The provider sent them back without signing them in, as when they gave up.
    GivenUp,
    /// It was begun in another browser, or too long ago.
    Expired,
    /// Their email is that of a user who signs in another way.
    OtherWay,
    /// The cloud does not let them in.
    NotAllowed,
    /// The provider does not do its part.
    ProviderFailed,
}

/// A way to sign in.
#[derive(Debug, Serialize, ToSchema)]
pub struct Provider {
    /// Its name in the address `/auth/{provider}/login`.
    name: String,
    /// What people know it as.
    title: String,
}

/// What a login is begun with.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LoginQuery {
    /// The address on this cloud to go to in the end, from its first `/`.
    #[serde(default = "get_home")]
    #[param(default = "/")]
    return_to: String,
}

/// What a provider sends a browser back with.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    /// Why the provider did not sign them in.
    error: Option<String>,
}

/// What the address of a sign-in has that an operator prepared.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SignInQuery {
    secret: String,
}

/// Lists the ways to sign in.
#[utoipa::path(get, path = "/auth/providers", tag = "auth", responses((status = 200, body = Vec<Provider>)))]
pub async fn list_providers(State(shared): State<Arc<Shared>>) -> Json<Vec<Provider>> {
    let providers = shared.logins.list();
    Json(
        providers
            .map(|(name, title)| Provider {
                name: name.to_owned(),
                title: title.to_owned(),
            })
            .collect(),
    )
}

/// Sends a browser to a provider, to sign in.
///
/// If the provider does not answer, a cloud that serves pages sends the browser to `/login?error=provider-failed`, and one
/// without answers with 502.
#[utoipa::path(
    get,
    path = "/auth/{provider}/login",
    tag = "auth",
    params(("provider" = String, Path), LoginQuery),
    responses(
        (status = 303, description = "To the provider, or back to the sign-in page"),
        (status = 404, body = ErrorBody),
        (status = 502, body = ErrorBody),
    )
)]
pub async fn begin_login(
    State(shared): State<Arc<Shared>>,
    Path(provider): Path<String>,
    Query(query): Query<LoginQuery>,
) -> Result<Response, ApiError> {
    check_own_address(&shared, &query.return_to)?;
    let beginning = match shared.logins.begin(&provider, &query.return_to).await {
        Ok(beginning) => beginning,
        Err(error) => return shared.end_login(error),
    };
    let cookie = shared.cookies.set(LOGIN, &beginning.state, LOGIN_LIFETIME);
    let to_provider = Redirect::to(beginning.url.as_str());
    Ok(([(header::SET_COOKIE, cookie)], to_provider).into_response())
}

/// Takes a browser back from a provider, and signs it in.
///
/// If that fails, a cloud that serves pages sends the browser to `/login?error=<code>`, and one without answers with an
/// error. The code is `given-up`, `expired`, `other-way`, `not-allowed` or `provider-failed`.
#[utoipa::path(
    get,
    path = "/auth/{provider}/callback",
    tag = "auth",
    params(("provider" = String, Path), CallbackQuery),
    responses(
        (status = 303, description = "To where the login was to lead, or back to the sign-in page"),
        (status = 403, body = ErrorBody),
        (status = 502, body = ErrorBody),
    )
)]
pub async fn finish_login(
    State(shared): State<Arc<Shared>>,
    Path(provider): Path<String>,
    Query(query): Query<CallbackQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let kept_state = find_cookie(&headers, &shared.cookies.name(LOGIN)).unwrap_or_default();
    let (Some(code), Some(state)) = (&query.code, &query.state) else {
        let reason = query.error.as_deref().unwrap_or("it gave no code");
        let error = ApiError::Forbidden(format!("you are not signed in: {reason}"));
        return shared.lead_to_login(LoginFault::GivenUp, error);
    };
    let back = Return {
        code,
        state,
        kept_state: &kept_state,
    };
    let (user, return_to) = match shared.logins.finish(&provider, &back).await {
        Ok(finished) => finished,
        Err(error) => return shared.end_login(error),
    };
    let accounts = &shared.config.accounts;
    if accounts
        .admins
        .iter()
        .any(|email| email.trim().eq_ignore_ascii_case(&user.email))
    {
        shared
            .users
            .make_admins(std::slice::from_ref(&user.email))
            .await?;
    }
    shared
        .projects
        .ensure_personal(&user, accounts.qpu_seconds)
        .await?;
    let secret = shared.sessions.begin(&user).await?;
    let cookies = AppendHeaders([
        (header::SET_COOKIE, shared.keep_session(&secret)),
        (header::SET_COOKIE, shared.cookies.remove(LOGIN)),
    ]);
    Ok((cookies, Redirect::to(&return_to)).into_response())
}

/// Signs a browser in with an address that `qrace-cloud sign-in` printed, which is good for once.
///
/// It is there only while the cloud is for its own machine alone.
#[utoipa::path(
    get,
    path = "/auth/sign-in",
    tag = "auth",
    params(SignInQuery),
    responses(
        (status = 303, description = "To the first page, or back to the sign-in page"),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn sign_in(
    State(shared): State<Arc<Shared>>,
    query: Result<Query<SignInQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    if !shared.config.server.is_for_own_machine() {
        return Err(ApiError::NotFound("such path"));
    }
    let secret = query.map_or_else(|_| String::new(), |Query(query)| query.secret);
    match shared.sessions.accept(&secret).await {
        Ok(secret) => {
            let cookie = [(header::SET_COOKIE, shared.keep_session(&secret))];
            Ok((cookie, Redirect::to("/")).into_response())
        }
        Err(error) => shared.end_login(error),
    }
}

/// Signs a browser out.
#[utoipa::path(
    post,
    path = "/auth/logout",
    tag = "auth",
    responses((status = 204, description = "Signed out"), (status = 401, body = ErrorBody))
)]
pub async fn log_out(
    State(shared): State<Arc<Shared>>,
    _: Browser,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if let Some(secret) = find_cookie(&headers, &shared.cookies.name(SESSION)) {
        shared.sessions.end(&secret).await?;
    }
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, shared.cookies.remove(SESSION))],
    ))
}

impl LoginFault {
    /// The word for it in an address.
    fn code(self) -> &'static str {
        match self {
            Self::GivenUp => "given-up",
            Self::Expired => "expired",
            Self::OtherWay => "other-way",
            Self::NotAllowed => "not-allowed",
            Self::ProviderFailed => "provider-failed",
        }
    }
}

impl Shared {
    /// The cookie of a session that has begun.
    fn keep_session(&self, secret: &str) -> HeaderValue {
        let lifetime = TimeDelta::hours(self.config.accounts.session_hours.into());
        self.cookies.set(SESSION, secret, lifetime)
    }

    /// Answers a login that failed. What is not about signing in stays an error.
    fn end_login(&self, error: AccountError) -> Result<Response, ApiError> {
        let fault = match error {
            AccountError::OldLogin => LoginFault::Expired,
            AccountError::OtherLogin => LoginFault::OtherWay,
            AccountError::Refused(_) => LoginFault::NotAllowed,
            AccountError::Provider { .. } => LoginFault::ProviderFailed,
            _ => return Err(error.into()),
        };
        self.lead_to_login(fault, error.into())
    }

    /// Sends a browser to the sign-in page, or answers with the error if the cloud serves no pages. Nothing of what the
    /// provider said goes into the address.
    fn lead_to_login(&self, fault: LoginFault, error: ApiError) -> Result<Response, ApiError> {
        if self.config.server.pages.is_none() {
            return Err(error);
        }
        let address = format!("{LOGIN_PAGE}?error={}", fault.code());
        Ok(Redirect::to(&address).into_response())
    }
}

/// Refuses an address of another site, to which a link could otherwise lead people by way of this cloud.
fn check_own_address(shared: &Shared, address: &str) -> Result<(), ApiError> {
    let own = &shared.config.server.url;
    // As a browser reads it, to which `//host` and `/\host` are other sites.
    let is_own = address.len() <= MAX_ADDRESS_LENGTH
        && address.starts_with('/')
        && own
            .join(address)
            .is_ok_and(|url| url.origin() == own.origin());
    if is_own {
        Ok(())
    } else {
        Err(ApiError::Invalid(
            "return_to is a short address on this cloud, as /jobs".to_owned(),
        ))
    }
}

/// Where a login leads if it names no page.
fn get_home() -> String {
    "/".to_owned()
}
