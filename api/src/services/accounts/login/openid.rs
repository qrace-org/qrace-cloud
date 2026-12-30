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

//! Providers that speak OpenID Connect.

use std::time::{Duration, Instant};

use openidconnect::core::{
    CoreAuthenticationFlow, CoreClient, CoreProviderMetadata, CoreUserInfoClaims,
};
use openidconnect::{
    AccessTokenHash, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointMaybeSet,
    EndpointNotSet, EndpointSet, IssuerUrl, Nonce, OAuth2TokenResponse, PkceCodeChallenge,
    PkceCodeVerifier, RedirectUrl, Scope, TokenResponse,
};
use tokio::sync::Mutex;
use url::Url;

use super::Attempt;
use super::http::Client;
use super::provider::{Person, ProviderConfig};

/// How long what a provider says of itself is kept, such as the keys it signs with.
const KEPT_FOR: Duration = Duration::from_secs(300);

/// What openidconnect calls a client that knows where to send people and where to ask who they are.
type ReadyClient = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

/// A provider that speaks OpenID Connect.
#[derive(Debug)]
pub(super) struct OpenId {
    issuer: IssuerUrl,
    client_id: ClientId,
    client_secret: ClientSecret,
    is_email_trusted: bool,
    callback: RedirectUrl,
    http: Client,
    description: Mutex<Option<(Instant, CoreProviderMetadata)>>,
}

impl OpenId {
    /// A client of an OpenID provider, which is asked for its description at the first login.
    pub(super) fn new(
        config: &ProviderConfig,
        issuer: &Url,
        is_email_trusted: bool,
        callback: Url,
        http: Client,
    ) -> Result<Self, String> {
        // A URL adds a slash to one without a path, and the issuer has to be to the letter what the provider says.
        let text = if issuer.path() == "/" {
            issuer.as_str().trim_end_matches('/')
        } else {
            issuer.as_str()
        };
        Ok(Self {
            issuer: IssuerUrl::new(text.to_owned()).map_err(|error| error.to_string())?,
            client_id: ClientId::new(config.client_id.clone()),
            client_secret: ClientSecret::new(config.client_secret.reveal().to_owned()),
            is_email_trusted,
            callback: RedirectUrl::from_url(callback),
            http,
            description: Mutex::new(None),
        })
    }

    /// Where someone signs in with the provider.
    pub(super) async fn get_url(&self, attempt: &Attempt) -> Result<Url, String> {
        let client = self.get_client().await?;
        let verifier = PkceCodeVerifier::new(attempt.verifier.clone());
        let state = CsrfToken::new(attempt.state.clone());
        let nonce = Nonce::new(attempt.nonce.clone());
        let request = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                || state,
                || nonce,
            )
            .add_scope(Scope::new("email".to_owned()))
            .set_pkce_challenge(PkceCodeChallenge::from_code_verifier_sha256(&verifier));
        Ok(request.url().0)
    }

    /// Asks the provider who came back with a code, and checks that its answer is signed and for this login.
    pub(super) async fn identify(&self, code: &str, attempt: &Attempt) -> Result<Person, String> {
        let client = self.get_client().await?;
        let tokens = client
            .exchange_code(AuthorizationCode::new(code.to_owned()))
            .map_err(|error| error.to_string())?
            .set_pkce_verifier(PkceCodeVerifier::new(attempt.verifier.clone()))
            .request_async(&self.http)
            .await
            .map_err(|error| describe(&error))?;
        let id_token = tokens.id_token().ok_or("it did not say who signed in")?;
        let verifier = client.id_token_verifier();
        let claims = id_token
            .claims(&verifier, &Nonce::new(attempt.nonce.clone()))
            .map_err(|error| describe(&error))?;
        if let Some(expected) = claims.access_token_hash() {
            let key = id_token
                .signing_key(&verifier)
                .map_err(|error| describe(&error))?;
            let algorithm = id_token.signing_alg().map_err(|error| describe(&error))?;
            let actual = AccessTokenHash::from_token(tokens.access_token(), algorithm, key)
                .map_err(|error| describe(&error))?;
            if actual != *expected {
                return Err("its two answers do not belong together".to_owned());
            }
        }
        let subject = claims.subject().clone();
        let (email, is_checked) = if let Some(email) = claims.email() {
            (Some(email.to_string()), claims.email_verified())
        } else {
            let request = client
                .user_info(tokens.access_token().clone(), Some(subject.clone()))
                .map_err(|error| error.to_string())?;
            let more: CoreUserInfoClaims = request
                .request_async(&self.http)
                .await
                .map_err(|error| describe(&error))?;
            (
                more.email().map(|email| email.to_string()),
                more.email_verified(),
            )
        };
        let is_theirs = is_checked.unwrap_or(self.is_email_trusted);
        Ok(Person {
            subject: subject.to_string(),
            checked_email: email.filter(|_| is_theirs),
        })
    }

    /// The client, once the provider has described itself.
    async fn get_client(&self) -> Result<ReadyClient, String> {
        let description = self.get_description().await?;
        let client = CoreClient::from_provider_metadata(
            description,
            self.client_id.clone(),
            Some(self.client_secret.clone()),
        );
        Ok(client.set_redirect_uri(self.callback.clone()))
    }

    /// What the provider says of itself, asked again when it is old.
    async fn get_description(&self) -> Result<CoreProviderMetadata, String> {
        let mut kept = self.description.lock().await;
        if let Some((asked, description)) = &*kept
            && asked.elapsed() < KEPT_FOR
        {
            return Ok(description.clone());
        }
        let description = CoreProviderMetadata::discover_async(self.issuer.clone(), &self.http)
            .await
            .map_err(|error| describe(&error))?;
        *kept = Some((Instant::now(), description.clone()));
        Ok(description)
    }
}

/// An error with what caused it, which its own text leaves out.
fn describe(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text = format!("{text}: {error}");
        cause = error.source();
    }
    text
}
