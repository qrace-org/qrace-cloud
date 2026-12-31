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

//! A provider, and whom of its people it lets in.

use std::fmt;

use serde::Deserialize;
use url::Url;

use super::Attempt;
use super::github::GitHub;
use super::http::Client;
use super::openid::OpenId;
use crate::services::accounts::error::AccountError;
use crate::services::accounts::users::Identity;

/// A provider that people sign in with, as the configuration has it.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "Settings")]
pub struct ProviderConfig {
    /// Its name in addresses, of small letters, digits and `-`.
    pub name: String,
    /// What people know it as.
    pub title: String,
    pub kind: ProviderKind,
    /// What the provider calls this cloud.
    pub client_id: String,
    /// What this cloud shows the provider.
    pub client_secret: Secret,
    /// What follows the `@` in the emails it lets in. None lets in all.
    pub email_domains: Vec<String>,
    /// Whether someone with the email of a user who came with another provider is that user. Only for a provider that is
    /// trusted as much as the others, as whoever has an email there gets the account.
    pub is_linked_by_email: bool,
}

/// How a provider says who someone is.
#[derive(Debug, Clone)]
pub enum ProviderKind {
    /// OpenID Connect, as universities, Google and Microsoft have it.
    OpenId {
        /// The address below which the provider describes itself, at `/.well-known/openid-configuration`.
        issuer: Url,
        /// Whether to believe its emails when it does not say that it checked them, as Microsoft's does not. Only for one
        /// whose people cannot choose their email.
        is_email_trusted: bool,
    },
    /// GitHub, or a GitHub Enterprise of one's own.
    GitHub { url: Url, api_url: Url },
}

/// The settings of a provider of any kind, side by side as the file has them. An unknown one is an error: a misspelt
/// `email_domains` would let in everyone.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    name: String,
    title: String,
    kind: KindName,
    client_id: String,
    client_secret: Secret,
    #[serde(default)]
    email_domains: Vec<String>,
    #[serde(default)]
    is_linked_by_email: bool,
    issuer: Option<Url>,
    is_email_trusted: Option<bool>,
    url: Option<Url>,
    api_url: Option<Url>,
}

/// The kinds of providers, as a configuration names them.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum KindName {
    OpenId,
    GitHub,
}

/// A text that is never printed.
#[derive(Clone, Deserialize)]
pub struct Secret(String);

/// A provider that is ready for use.
#[derive(Debug)]
pub(super) struct Provider {
    config: ProviderConfig,
    kind: Kind,
}

/// What talks to a provider of each kind.
#[derive(Debug)]
#[expect(clippy::large_enum_variant, reason = "a cloud has a few of them")]
enum Kind {
    OpenId(OpenId),
    GitHub(GitHub),
}

impl Secret {
    /// Hides a text.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text itself, for the provider that it is for.
    pub(super) fn reveal(&self) -> &str {
        &self.0
    }
}

impl TryFrom<Settings> for ProviderConfig {
    type Error = String;

    fn try_from(settings: Settings) -> Result<Self, String> {
        let kind = match settings.kind {
            KindName::OpenId => {
                if settings.url.is_some() || settings.api_url.is_some() {
                    return Err("url and api_url are for a login of the kind github".to_owned());
                }
                ProviderKind::OpenId {
                    issuer: settings
                        .issuer
                        .ok_or("a login of the kind openid needs an issuer")?,
                    is_email_trusted: settings.is_email_trusted.unwrap_or(false),
                }
            }
            KindName::GitHub => {
                if settings.issuer.is_some() || settings.is_email_trusted.is_some() {
                    return Err(
                        "issuer and is_email_trusted are for a login of the kind openid".to_owned(),
                    );
                }
                ProviderKind::GitHub {
                    url: settings.url.unwrap_or_else(get_github_url),
                    api_url: settings.api_url.unwrap_or_else(get_github_api_url),
                }
            }
        };
        Ok(Self {
            name: settings.name,
            title: settings.title,
            kind,
            client_id: settings.client_id,
            client_secret: settings.client_secret,
            email_domains: settings.email_domains,
            is_linked_by_email: settings.is_linked_by_email,
        })
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(…)")
    }
}

impl Provider {
    /// Checks a configuration, and asks the provider nothing yet.
    pub(super) fn new(
        config: ProviderConfig,
        callback: Url,
        client: Client,
    ) -> Result<Self, String> {
        let is_name_fine =
            |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-';
        if config.name.is_empty() || !config.name.chars().all(is_name_fine) {
            return Err(format!(
                "the login '{}' needs a name of small letters, digits and '-'",
                config.name
            ));
        }
        let kind = match &config.kind {
            ProviderKind::OpenId {
                issuer,
                is_email_trusted,
            } => {
                check_encrypted(issuer)?;
                Kind::OpenId(OpenId::new(
                    &config,
                    issuer,
                    *is_email_trusted,
                    callback,
                    client,
                )?)
            }
            ProviderKind::GitHub { url, api_url } => {
                check_encrypted(url)?;
                check_encrypted(api_url)?;
                Kind::GitHub(GitHub::new(&config, url, api_url, callback, client)?)
            }
        };
        Ok(Self { config, kind })
    }

    /// What people know the provider by.
    pub(super) fn title(&self) -> &str {
        &self.config.title
    }

    /// Whether a login of this provider is that of the user who has its email.
    pub(super) fn is_linked_by_email(&self) -> bool {
        self.config.is_linked_by_email
    }

    /// Where someone signs in with the provider.
    pub(super) async fn get_url(&self, attempt: &Attempt) -> Result<Url, AccountError> {
        match &self.kind {
            Kind::OpenId(provider) => provider
                .get_url(attempt)
                .await
                .map_err(|reason| self.fail(reason)),
            Kind::GitHub(provider) => Ok(provider.get_url(attempt)),
        }
    }

    /// Asks the provider who signed in, and refuses one whom the configuration does not let in.
    pub(super) async fn identify(
        &self,
        code: &str,
        attempt: &Attempt,
    ) -> Result<Identity, AccountError> {
        let found = match &self.kind {
            Kind::OpenId(provider) => provider.identify(code, attempt).await,
            Kind::GitHub(provider) => provider.identify(code, attempt).await,
        };
        let person = found.map_err(|reason| self.fail(reason))?;
        let refuse = |reason: String| Err(AccountError::Refused(reason));
        let Some(email) = person.checked_email else {
            return refuse(format!(
                "{} has no email of yours that it has checked",
                self.config.title
            ));
        };
        if !self.lets_in(&email) {
            return refuse(format!(
                "this cloud does not let in {email} with {}",
                self.config.title
            ));
        }
        Ok(Identity {
            provider: self.config.name.clone(),
            subject: person.subject,
            email,
        })
    }

    /// Whether someone with this email may sign in.
    fn lets_in(&self, email: &str) -> bool {
        let domains = &self.config.email_domains;
        let own = email.rsplit_once('@').map(|(_, domain)| domain);
        domains.is_empty()
            || own.is_some_and(|own| {
                domains
                    .iter()
                    .any(|domain| domain.eq_ignore_ascii_case(own))
            })
    }

    /// The error of a login that the provider did not carry out.
    fn fail(&self, reason: String) -> AccountError {
        AccountError::Provider {
            provider: self.config.title.clone(),
            reason,
        }
    }
}

/// Someone, as a provider knows them.
#[derive(Debug)]
pub(super) struct Person {
    pub(super) subject: String,
    /// Their email, if the provider has checked that it is theirs.
    pub(super) checked_email: Option<String>,
}

/// Refuses an address where the cloud's secret could be read on the way, but for one of this machine.
fn check_encrypted(url: &Url) -> Result<(), String> {
    let is_own = match url.host() {
        Some(url::Host::Domain(name)) => name == "localhost",
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    };
    if url.scheme() == "https" || is_own {
        Ok(())
    } else {
        Err(format!("{url} has to begin with https"))
    }
}

/// Where GitHub is.
fn get_github_url() -> Url {
    "https://github.com".parse().expect("an address")
}

/// Where the API of GitHub is.
fn get_github_api_url() -> Url {
    "https://api.github.com".parse().expect("an address")
}
