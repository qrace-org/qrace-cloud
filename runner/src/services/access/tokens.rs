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

//! The jobs' JSON Web Tokens, signed with HMAC-SHA256, as PyJWT writes and checks them

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::Utc;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;

/// What a job's token says
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claims {
    pub job_id: String,
    pub user_id: String,
    /// whether the job may be pulse-level, as the cloud says of its project
    pub is_pulse_allowed: bool,
    /// the project that the job is for, if the cloud says so
    pub project_id: Option<String>,
}

/// The token was not signed with the secret, has expired, or claims too little
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("not authenticated")]
pub struct InvalidToken;

/// A token of the claims that expires in `ttl` seconds
pub fn encode(claims: &Claims, secret: &str, ttl: f64) -> String {
    let now = Utc::now().timestamp_micros() as f64 / 1e6;
    sign(
        secret,
        &json!({
            "job": claims.job_id,
            "exp": (now + ttl) as i64,
            "sub": claims.user_id,
            "pulse": claims.is_pulse_allowed,
            "project": claims.project_id,
        }),
    )
}

/// The claims of the token, if it was signed with the secret and holds now
pub fn decode(token: &str, secret: &str) -> Result<Claims, InvalidToken> {
    let (message, signature) = token.rsplit_once('.').ok_or(InvalidToken)?;
    let (header, payload) = message.split_once('.').ok_or(InvalidToken)?;
    check_header(header)?;
    get_mac(secret, message)
        .verify_slice(&decode_part(signature)?)
        .map_err(|_| InvalidToken)?;
    let payload = read_json(payload)?;
    check_times(&payload)?;
    read_claims(&payload)
}

/// A token of the payload, signed with the secret
fn sign(secret: &str, payload: &Value) -> String {
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
    let message = format!("{header}.{}", URL_SAFE_NO_PAD.encode(payload.to_string()));
    let signature = get_mac(secret, &message).finalize().into_bytes();
    format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature))
}

/// Refuses a token that says it is signed another way
fn check_header(header: &str) -> Result<(), InvalidToken> {
    let header = read_json(header)?;
    let algorithm = header.get("alg").and_then(Value::as_str);
    let has_bad_key_id = header.get("kid").is_some_and(|kid| !kid.is_string());
    if algorithm != Some("HS256") || has_bad_key_id {
        return Err(InvalidToken);
    }
    Ok(())
}

/// The JSON of a base64 part of a token
fn read_json(text: &str) -> Result<Value, InvalidToken> {
    serde_json::from_slice(&decode_part(text)?).map_err(|_| InvalidToken)
}

/// The bytes of a base64 part of a token
fn decode_part(text: &str) -> Result<Vec<u8>, InvalidToken> {
    URL_SAFE_NO_PAD
        .decode(text.trim_end_matches('='))
        .map_err(|_| InvalidToken)
}

/// The HMAC of the message with the secret
fn get_mac(secret: &str, message: &str) -> Hmac<Sha256> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    mac.update(message.as_bytes());
    mac
}

/// Refuses a token from the future or expired
fn check_times(payload: &Value) -> Result<(), InvalidToken> {
    let now = Utc::now().timestamp_micros() as f64 / 1e6;
    for name in ["iat", "nbf"] {
        if let Some(value) = payload.get(name)
            && read_seconds(value)? > now
        {
            return Err(InvalidToken);
        }
    }
    if let Some(value) = payload.get("exp")
        && read_seconds(value)? <= now
    {
        return Err(InvalidToken);
    }
    Ok(())
}

/// A claim of a time, as Python's `int` reads it
fn read_seconds(value: &Value) -> Result<f64, InvalidToken> {
    match value {
        Value::Number(number) => number.as_f64().map(f64::trunc),
        Value::String(text) => text.trim().parse::<i64>().ok().map(|time| time as f64),
        Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
        _ => None,
    }
    .ok_or(InvalidToken)
}

/// What the payload of a job's token says
fn read_claims(payload: &Value) -> Result<Claims, InvalidToken> {
    let claim = |name: &str| payload.get(name);
    if claim("aud").is_some_and(is_truthy) || claim("jti").is_some_and(|jti| !jti.is_string()) {
        return Err(InvalidToken);
    }
    let text = |name: &str| match claim(name) {
        Some(Value::String(text)) => Ok(text.clone()),
        _ => Err(InvalidToken),
    };
    Ok(Claims {
        user_id: text("sub")?,
        job_id: text("job")?,
        is_pulse_allowed: claim("pulse") == Some(&Value::Bool(true)),
        project_id: text("project").ok(),
    })
}

/// Whether Python would take the claim as true
fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(entries) => !entries.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A token's claims, pulse-level allowed
    fn claims() -> Claims {
        Claims {
            job_id: "a job".to_owned(),
            user_id: "a user".to_owned(),
            is_pulse_allowed: true,
            project_id: Some("a project".to_owned()),
        }
    }

    #[test]
    fn a_token_reads_back_until_it_expires() {
        let token = encode(&claims(), "secret", 100.0);

        assert_eq!(decode(&token, "secret"), Ok(claims()));
        assert_eq!(decode(&token, "another secret"), Err(InvalidToken));
        assert_eq!(
            decode(&encode(&claims(), "secret", -1.0), "secret"),
            Err(InvalidToken)
        );
    }

    #[test]
    fn only_a_true_pulse_claim_allows_pulses() {
        for pulse in [json!(1), json!("true"), json!(null)] {
            let token = sign("secret", &json!({"job": "j", "sub": "u", "pulse": pulse}));

            assert!(!decode(&token, "secret").unwrap().is_pulse_allowed);
        }
    }
}
