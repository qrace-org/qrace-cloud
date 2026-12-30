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

//! GitHub, which has OAuth 2 and a way of its own to say who someone is.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use openidconnect::HttpRequest;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use url::Url;
use url::form_urlencoded::Serializer;

use super::Attempt;
use super::http::Client;
use super::provider::{Person, ProviderConfig, Secret};

/// GitHub, or a GitHub Enterprise.
#[derive(Debug)]
pub(super) struct GitHub {
    authorize_url: Url,
    token_url: Url,
    user_url: Url,
    emails_url: Url,
    client_id: String,
    client_secret: Secret,
    callback: Url,
    http: Client,
}

/// GitHub's answer to a code, which has the status 200 even if it is an error.
#[derive(Deserialize)]
struct TokenAnswer {
    access_token: Option<String>,
    error_description: Option<String>,
}

/// What GitHub tells of an account.
#[derive(Deserialize)]
struct Account {
    id: u64,
}

/// An email of an account.
#[derive(Deserialize)]
struct Email {
    email: String,
    primary: bool,
    verified: bool,
}

impl GitHub {
    /// A client of GitHub, or of a server of the same kind.
    pub(super) fn new(
        config: &ProviderConfig,
        url: &Url,
        api_url: &Url,
        callback: Url,
        http: Client,
    ) -> Result<Self, String> {
        Ok(Self {
            authorize_url: extend(url, &["login", "oauth", "authorize"])?,
            token_url: extend(url, &["login", "oauth", "access_token"])?,
            user_url: extend(api_url, &["user"])?,
            emails_url: extend(api_url, &["user", "emails"])?,
            client_id: config.client_id.clone(),
            client_secret: config.client_secret.clone(),
            callback,
            http,
        })
    }

    /// Where someone signs in with GitHub.
    pub(super) fn get_url(&self, attempt: &Attempt) -> Url {
        let mut url = self.authorize_url.clone();
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", self.callback.as_str())
            .append_pair("scope", "user:email")
            .append_pair("state", &attempt.state)
            .append_pair(
                "code_challenge",
                &URL_SAFE_NO_PAD.encode(Sha256::digest(&attempt.verifier)),
            )
            .append_pair("code_challenge_method", "S256");
        url
    }

    /// Asks GitHub who came back with a code.
    pub(super) async fn identify(&self, code: &str, attempt: &Attempt) -> Result<Person, String> {
        let form = Serializer::new(String::new())
            .append_pair("client_id", &self.client_id)
            .append_pair("client_secret", self.client_secret.reveal())
            .append_pair("code", code)
            .append_pair("redirect_uri", self.callback.as_str())
            .append_pair("code_verifier", &attempt.verifier)
            .finish();
        let request = http::Request::post(self.token_url.as_str())
            .header("content-type", "application/x-www-form-urlencoded")
            .body(form.into_bytes());
        let answer: TokenAnswer = self.ask(request).await?;
        let Some(token) = answer.access_token else {
            return Err(answer
                .error_description
                .unwrap_or_else(|| "it gave no token".to_owned()));
        };
        let account: Account = self.get(&self.user_url, &token).await?;
        let emails: Vec<Email> = self.get(&self.emails_url, &token).await?;
        let checked = emails
            .into_iter()
            .find(|email| email.primary && email.verified);
        Ok(Person {
            subject: account.id.to_string(),
            checked_email: checked.map(|email| email.email),
        })
    }

    /// Asks GitHub's API for something of the one whom the token is for.
    async fn get<T: DeserializeOwned>(&self, url: &Url, token: &str) -> Result<T, String> {
        let request =
            http::Request::get(url.as_str()).header("authorization", format!("Bearer {token}"));
        self.ask(request.body(Vec::new())).await
    }

    /// Sends a request, and reads the JSON of its answer.
    async fn ask<T: DeserializeOwned>(
        &self,
        request: http::Result<HttpRequest>,
    ) -> Result<T, String> {
        let mut request = request.map_err(|error| error.to_string())?;
        request
            .headers_mut()
            .insert("accept", http::HeaderValue::from_static("application/json"));
        let answer = self
            .http
            .send(request)
            .await
            .map_err(|error| error.to_string())?;
        if !answer.status().is_success() {
            return Err(format!("it answered {}", answer.status()));
        }
        serde_json::from_slice(answer.body()).map_err(|error| error.to_string())
    }
}

/// An address below another.
fn extend(url: &Url, names: &[&str]) -> Result<Url, String> {
    let mut extended = url.clone();
    let mut path = extended
        .path_segments_mut()
        .map_err(|()| format!("{url} is no address of a server"))?;
    path.pop_if_empty().extend(names);
    drop(path);
    Ok(extended)
}
