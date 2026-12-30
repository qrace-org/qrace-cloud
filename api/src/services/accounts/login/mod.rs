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

//! Signing in with a provider that a cloud trusts.
//!
//! The cloud sends a browser to the provider with a secret, the state. The provider sends it back with the state and a code,
//! which the cloud exchanges for who they are. Each state is good for one login, by the browser that began it.

mod github;
mod http;
mod openid;
mod provider;

use std::collections::BTreeMap;

use chrono::{TimeDelta, Utc};
use sqlx::Row;
use url::Url;

use provider::Provider;

use crate::libs::db::Db;
use crate::libs::db::time::to_millis;
use crate::services::accounts::error::AccountError;
use crate::services::accounts::secret::{generate_secret, hash_secret};
use crate::services::accounts::users::{User, Users};
pub use provider::{ProviderConfig, ProviderKind, Secret};

/// How long someone may take to sign in with their provider.
const PATIENCE: TimeDelta = TimeDelta::minutes(10);

/// The ways to sign in to a cloud.
#[derive(Debug)]
pub struct Logins {
    db: Db,
    providers: BTreeMap<String, Provider>,
}

/// A login that has begun.
#[derive(Debug, Clone)]
pub struct Beginning {
    /// Where the browser is to go.
    pub url: Url,
    /// The secret that the browser is to show when it comes back.
    pub state: String,
}

/// What a browser brings back from a provider.
#[derive(Debug, Clone)]
pub struct Return<'a> {
    pub code: &'a str,
    /// The state in the address.
    pub state: &'a str,
    /// The state that the browser kept itself.
    pub kept_state: &'a str,
}

/// What a provider is given to know a login again by.
struct Attempt {
    state: String,
    nonce: String,
    /// The secret of which the provider gets the hash at first, and which goes with the code after.
    verifier: String,
}

impl Logins {
    /// The ways that a configuration has.
    ///
    /// # Arguments
    ///
    /// * `get_callback` - Gives the address to which the provider of a name sends browsers back
    ///
    /// # Errors
    ///
    /// Fails if a provider cannot be used as it is configured.
    pub fn new(
        db: Db,
        configs: Vec<ProviderConfig>,
        get_callback: impl Fn(&str) -> Url,
    ) -> Result<Self, String> {
        let client = http::Client::new()?;
        let mut providers = BTreeMap::new();
        for config in configs {
            let name = config.name.clone();
            let provider = Provider::new(config, get_callback(&name), client.clone())?;
            if providers.insert(name.clone(), provider).is_some() {
                return Err(format!("two logins have the name {name}"));
            }
        }
        Ok(Self { db, providers })
    }

    /// Lists the providers' names and what people know them as.
    pub fn list(&self) -> impl Iterator<Item = (&str, &str)> {
        self.providers
            .iter()
            .map(|(name, provider)| (name.as_str(), provider.title()))
    }

    /// Begins to sign someone in.
    ///
    /// # Arguments
    ///
    /// * `return_to` - The address that the browser goes to in the end
    ///
    /// # Errors
    ///
    /// Fails if there is no such provider, or if it does not answer.
    pub async fn begin(&self, provider: &str, return_to: &str) -> Result<Beginning, AccountError> {
        let attempt = Attempt {
            state: generate_secret(),
            nonce: generate_secret(),
            verifier: generate_secret(),
        };
        let url = self.get(provider)?.get_url(&attempt).await?;
        sqlx::query(
            "INSERT INTO login_attempts (state_hash, provider, nonce, verifier, return_to, expires_at) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(hash_secret(&attempt.state))
        .bind(provider)
        .bind(&attempt.nonce)
        .bind(&attempt.verifier)
        .bind(return_to)
        .bind(to_millis(Utc::now() + PATIENCE))
        .execute(self.db.pool())
        .await?;
        Ok(Beginning {
            url,
            state: attempt.state,
        })
    }

    /// Signs in the one who came back from a provider, and gives where they are to go.
    ///
    /// # Errors
    ///
    /// Refuses a browser that did not begin this login, one that took too long, and someone whom the provider or the
    /// configuration does not let in.
    pub async fn finish(
        &self,
        provider: &str,
        back: &Return<'_>,
    ) -> Result<(User, String), AccountError> {
        let known = self.get(provider)?;
        // Else someone could be made to sign in as another, and send their jobs from that account.
        if back.state != back.kept_state {
            return Err(AccountError::OldLogin);
        }
        // Deleted as it is read, so that it is good for once.
        let row = sqlx::query(
            "DELETE FROM login_attempts WHERE state_hash = $1 AND provider = $2 AND expires_at > $3 \
             RETURNING nonce, verifier, return_to",
        )
        .bind(hash_secret(back.state))
        .bind(provider)
        .bind(to_millis(Utc::now()))
        .fetch_optional(self.db.pool())
        .await?
        .ok_or(AccountError::OldLogin)?;
        let attempt = Attempt {
            state: back.state.to_owned(),
            nonce: row.try_get("nonce")?,
            verifier: row.try_get("verifier")?,
        };
        let identity = known.identify(back.code, &attempt).await?;
        let user = Users::new(self.db.clone())
            .sign_in(&identity, known.is_linked_by_email())
            .await?;
        Ok((user, row.try_get("return_to")?))
    }

    /// Finds a provider by its name.
    fn get(&self, provider: &str) -> Result<&Provider, AccountError> {
        self.providers
            .get(provider)
            .ok_or(AccountError::NotFound("way to sign in"))
    }
}
