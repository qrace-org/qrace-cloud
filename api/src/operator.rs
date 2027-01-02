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

//! What the operator of a cloud does on its machine, without signing in.

use chrono::{TimeDelta, Utc};
use url::Url;
use uuid::Uuid;

use crate::config::Config;
use crate::http::KEY_FILE;
use crate::libs::db::time::to_millis;
use crate::libs::db::{Db, DbError};
use crate::services::accounts::{AccountError, Projects, Sessions, Tokens, User, Users};
use crate::services::devices::{CloudKey, DeviceError, Devices, KeyError};

const TITLE: &str = "from the operator";
/// Where an address that signs a browser in leads.
const SIGN_IN_PATH: &str = "/api/v1/auth/sign-in";

/// What a token is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenScope {
    /// The jobs of the project that is its user's alone.
    OwnProject,
    /// All that its user may do.
    Everything,
}

/// Why no token was made.
#[derive(Debug, thiserror::Error)]
pub enum TokenError {
    #[error("{0:?} is no email")]
    NoEmail(String),
    #[error("a token lives from 1 to {0} days")]
    Lifetime(u32),
    #[error("{0} is shut out")]
    ShutOut(String),
    #[error("the threads of the cloud: {0}")]
    Threads(std::io::Error),
    #[error(transparent)]
    Accounts(#[from] AccountError),
    #[error(transparent)]
    Database(#[from] DbError),
}

/// Why there is no address that signs a browser in.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SignInError {
    #[error(
        "this is for a cloud that only its own machine reaches: server.address has to be 127.0.0.1 or ::1, \
         server.url one of them or localhost, and server.trusted_proxies empty"
    )]
    NotOwnMachine,
    #[error(transparent)]
    User(#[from] TokenError),
}

/// Why a device was not added.
#[derive(Debug, thiserror::Error)]
pub(crate) enum AddError {
    #[error(transparent)]
    Device(#[from] DeviceError),
    #[error("the key of the cloud, which it makes as it first starts: {0}")]
    Key(#[from] KeyError),
    #[error(transparent)]
    Database(#[from] DbError),
}

/// Makes a token of a user, and gives its secret, which is not kept.
///
/// Someone whom the cloud does not know becomes a user. The cloud may be running.
///
/// # Errors
///
/// Fails if the email is none, if the token would live too long, if the user is shut out, or if the database cannot be used.
pub async fn create_token(
    config: &Config,
    email: &str,
    scope: TokenScope,
    days: u32,
) -> Result<String, TokenError> {
    check_email(email)?;
    let max_days = config.accounts.max_token_days;
    if !(1..=max_days).contains(&days) {
        return Err(TokenError::Lifetime(max_days));
    }
    let db = Db::connect(&config.database.url).await?;
    let user = prepare_user(&db, config, email).await?;
    let project_id = match scope {
        TokenScope::OwnProject => Some(Projects::new(db.clone()).get_personal(&user).await?.id),
        TokenScope::Everything => None,
    };
    let tokens = Tokens::new(db.clone());
    let lifetime = TimeDelta::days(days.into());
    let (token, secret) = tokens
        .create(&user, project_id.as_deref(), None, TITLE, lifetime)
        .await?;
    note(&db, "create-token", &token.id).await?;
    db.close().await;
    Ok(secret)
}

/// Makes an address that signs a browser in as a user, once and within five minutes.
///
/// Someone whom the cloud does not know becomes a user. The cloud may be running.
///
/// # Errors
///
/// Fails if others than its own machine may reach the cloud, if the email is none, if the user is shut out, or if the database
/// cannot be used.
pub(crate) async fn create_sign_in(config: &Config, email: &str) -> Result<Url, SignInError> {
    if !config.server.is_for_own_machine() {
        return Err(SignInError::NotOwnMachine);
    }
    let secret = offer_session(config, email).await?;
    let mut url = config.server.url.clone();
    url.set_path(SIGN_IN_PATH);
    url.query_pairs_mut().append_pair("secret", &secret);
    Ok(url)
}

/// Prepares a device, and gives the command that makes a computer its runner, once and within 30 minutes. The cloud may be running.
///
/// # Errors
///
/// Fails if the name does not fit or is taken, if the cloud never started, or if its database or key cannot be used.
pub(crate) async fn add_device(config: &Config, name: &str) -> Result<String, AddError> {
    let fingerprint = CloudKey::read(&config.server.folder.join(KEY_FILE))?.fingerprint();
    let db = Db::connect(&config.database.url).await?;
    let token = Devices::new(db.clone()).offer_new(name, None).await?;
    note(&db, "add-device", name).await?;
    db.close().await;
    let url = config.server.url.as_str().trim_end_matches('/');
    // On one's own computer nobody needs a service, which only root makes.
    let sudo = if config.server.is_for_own_machine() {
        ""
    } else {
        "sudo "
    };
    Ok(format!(
        "{sudo}qrace-runner register --url {url} --token {} --fingerprint {fingerprint}",
        token.secret
    ))
}

/// Prepares a session of a user, and gives the secret that begins it.
async fn offer_session(config: &Config, email: &str) -> Result<String, TokenError> {
    check_email(email)?;
    let db = Db::connect(&config.database.url).await?;
    let user = prepare_user(&db, config, email).await?;
    let lifetime = TimeDelta::hours(config.accounts.session_hours.into());
    let secret = Sessions::new(db.clone(), lifetime).offer(&user).await?;
    note(&db, "create-sign-in", &user.id).await?;
    db.close().await;
    Ok(secret)
}

fn check_email(email: &str) -> Result<(), TokenError> {
    if email.contains('@') {
        return Ok(());
    }
    Err(TokenError::NoEmail(email.to_owned()))
}

/// Finds the user with an email, or makes them one, as when they sign in.
async fn prepare_user(db: &Db, config: &Config, email: &str) -> Result<User, TokenError> {
    let users = Users::new(db.clone());
    let user = users.ensure(email).await?;
    users.make_admins(&config.accounts.admins).await?;
    if !user.is_active {
        return Err(TokenError::ShutOut(user.email));
    }
    Projects::new(db.clone())
        .ensure_personal(&user, config.accounts.qpu_seconds)
        .await?;
    Ok(user)
}

/// Writes down what the operator did.
async fn note(db: &Db, action: &str, subject: &str) -> Result<(), DbError> {
    sqlx::query("INSERT INTO audit (id, happened_at, actor, action, subject) VALUES ($1, $2, 'operator', $3, $4)")
        .bind(Uuid::new_v4().to_string())
        .bind(to_millis(Utc::now()))
        .bind(action)
        .bind(subject)
        .execute(db.pool())
        .await?;
    Ok(())
}
