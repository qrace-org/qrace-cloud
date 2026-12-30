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

//! How a cloud and the runner of a device get to know each other: with a token that an administrator of the cloud made

use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use tokio_rustls::rustls::crypto::ring;
use ureq::Agent;
use ureq::http::Response;
use ureq::tls::{RootCerts, TlsConfig};

use crate::libs::cloud::keys::{KeyError, PrivateKey, PublicKey};

/// How long the cloud may take to answer
const TIMEOUT: Duration = Duration::from_secs(30);

/// Why the runner was not registered
#[derive(Debug, thiserror::Error)]
pub enum RegistrationError {
    #[error("the cloud does not answer: {0}")]
    Unreachable(#[from] ureq::Error),
    #[error("the cloud refused: {0}")]
    Refused(String),
    #[error("the key: {0}")]
    Key(#[from] KeyError),
}

/// What a cloud says when it refuses
#[derive(Deserialize)]
struct Refusal {
    detail: String,
}

/// Gets the public key of the cloud whose API is at an address
pub fn fetch_cloud_key(api_url: &str) -> Result<PublicKey, RegistrationError> {
    let answer = get_agent().get(format!("{api_url}/public-key")).call()?;
    let pem = read_answer(answer)?;
    Ok(PublicKey::from_pem(&pem)?)
}

/// Makes this computer the runner of the device that the token is for, known by its key from now on. The signature holds for
/// this token and this cloud alone, so nobody else can use it
pub fn register(
    api_url: &str,
    token: &str,
    key: &PrivateKey,
    cloud_key: &PublicKey,
) -> Result<(), RegistrationError> {
    let public_key = key.public_key();
    let message = format!(
        "register|{token}|{}|{}",
        public_key.fingerprint()?,
        cloud_key.fingerprint()?
    );
    let registration = json!({
        "token": token,
        "public_key": public_key.to_pem()?,
        "signature": key.sign(message.as_bytes())?,
    });
    let address = format!("{api_url}/registrations");
    let answer = get_agent().post(address).send_json(registration)?;
    read_answer(answer)?;
    Ok(())
}

// ring is deprecated for lack of post-quantum algorithms, but it is the one provider this build has
/// A client that trusts the authorities that this computer trusts. It follows no redirection, which could lead the token astray
#[allow(deprecated)]
fn get_agent() -> Agent {
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(ring::default_provider()))
        .build();
    Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(TIMEOUT))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into()
}

/// The body of an answer, or why the cloud refused
fn read_answer(mut answer: Response<ureq::Body>) -> Result<String, RegistrationError> {
    let body = answer.body_mut().read_to_string()?;
    if answer.status().is_success() {
        return Ok(body);
    }
    let reason = match serde_json::from_str::<Refusal>(&body) {
        Ok(refusal) => refusal.detail,
        Err(_) => format!("it answers {}, which no cloud does", answer.status()),
    };
    Err(RegistrationError::Refused(reason))
}
