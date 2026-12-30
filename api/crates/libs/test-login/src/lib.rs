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

//! A provider that signs in whom a test says, without a password. It speaks OpenID Connect at its address, and as GitHub does
//! below `/github`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::Utc;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use url::Url;

/// What the provider calls its only client.
pub const CLIENT_ID: &str = "a-cloud";
/// What that client has to show.
pub const CLIENT_SECRET: &str = "the-cloud's-secret";

const KEY: [u8; 32] = [7; 32];

/// The person who is at the provider now.
#[derive(Debug, Clone)]
pub struct Person {
    pub subject: u64,
    pub email: String,
    /// Whether the provider has checked the email. `None` leaves it unsaid.
    pub is_email_checked: Option<bool>,
}

/// What the provider does wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fault {
    #[default]
    None,
    /// It signs with a key that it does not publish.
    WrongKey,
    /// Its answer is for another client.
    WrongAudience,
    /// Its answer is that of an earlier login.
    WrongNonce,
}

/// A provider that runs until it is dropped.
#[derive(Debug)]
pub struct TestProvider {
    pub url: Url,
    state: Arc<Provider>,
    server: JoinHandle<()>,
}

/// A provider of logins, as its routes share it.
#[derive(Debug)]
struct Provider {
    url: String,
    now: Mutex<(Person, Fault)>,
    /// What each code was asked with.
    codes: Mutex<HashMap<String, HashMap<String, String>>>,
}

/// The fields of a form, or of a query.
type Fields = HashMap<String, String>;

impl TestProvider {
    /// Starts one on a free port, at which a person is.
    ///
    /// # Panics
    ///
    /// If it cannot, which fails the test.
    pub async fn start(person: Person) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let url = format!("http://{}", listener.local_addr().expect("a port"));
        let state = Arc::new(Provider {
            url: url.clone(),
            now: Mutex::new((person, Fault::None)),
            codes: Mutex::default(),
        });
        let router = Router::new()
            .route("/.well-known/openid-configuration", get(describe))
            .route("/keys", get(list_keys))
            .route("/authorize", get(authorize))
            .route("/token", post(give_token))
            .route("/github/login/oauth/authorize", get(authorize))
            .route("/github/login/oauth/access_token", post(give_token))
            .route("/github/user", get(get_account))
            .route("/github/user/emails", get(list_emails))
            .with_state(state.clone());
        let server =
            tokio::spawn(async move { axum::serve(listener, router).await.expect("a server") });
        Self {
            url: url.parse().expect("an address"),
            state,
            server,
        }
    }

    /// Lets another person be at the provider, which does something wrong or not.
    ///
    /// # Panics
    ///
    /// Never, unless a test did before.
    pub fn set(&self, person: Person, fault: Fault) {
        *self.state.now.lock().expect("no panic") = (person, fault);
    }
}

impl Drop for TestProvider {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// The description that OpenID clients ask for first.
async fn describe(State(provider): State<Arc<Provider>>) -> Json<Value> {
    let url = &provider.url;
    Json(json!({
        "issuer": url,
        "authorization_endpoint": format!("{url}/authorize"),
        "token_endpoint": format!("{url}/token"),
        "jwks_uri": format!("{url}/keys"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["EdDSA"],
    }))
}

/// The public keys, by which its tokens are verified.
async fn list_keys() -> Json<Value> {
    let public = SigningKey::from_bytes(&KEY).verifying_key();
    let x = URL_SAFE_NO_PAD.encode(public.as_bytes());
    Json(
        json!({"keys": [{"kty": "OKP", "crv": "Ed25519", "use": "sig", "alg": "EdDSA", "kid": "1", "x": x}]}),
    )
}

/// Sends the browser back at once, as if the person had signed in.
async fn authorize(State(provider): State<Arc<Provider>>, Query(asked): Query<Fields>) -> Redirect {
    let mut back: Url = asked["redirect_uri"].parse().expect("an address");
    let mut codes = provider.codes.lock().expect("no panic");
    let code = format!("code-{}", codes.len());
    back.query_pairs_mut()
        .append_pair("code", &code)
        .append_pair("state", &asked["state"]);
    codes.insert(code, asked);
    Redirect::to(back.as_str())
}

/// Exchanges a code for tokens, once, if the client is the one that sent the browser.
async fn give_token(
    State(provider): State<Arc<Provider>>,
    headers: HeaderMap,
    Form(form): Form<Fields>,
) -> Response {
    let begun = provider
        .codes
        .lock()
        .expect("no panic")
        .remove(&form["code"]);
    let Some(begun) = begun else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid_grant"})),
        )
            .into_response();
    };
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&form["code_verifier"]));
    if challenge != begun["code_challenge"] || !shows_secret(&headers, &form) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "invalid_client"})),
        )
            .into_response();
    }
    let (person, fault) = provider.now.lock().expect("no panic").clone();
    let mut answer = json!({"access_token": "for-the-api", "token_type": "Bearer"});
    if let Some(nonce) = begun.get("nonce") {
        answer["id_token"] = sign_claims(&provider.url, &person, nonce, fault).into();
    }
    Json(answer).into_response()
}

/// Whether a client shows its secret, in either of the ways that are allowed.
fn shows_secret(headers: &HeaderMap, form: &Fields) -> bool {
    let encode =
        |text: &str| url::form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>();
    let pair = format!("{}:{}", encode(CLIENT_ID), encode(CLIENT_SECRET));
    let basic = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(pair)
    );
    let in_header = headers
        .get(header::AUTHORIZATION)
        .is_some_and(|value| value.as_bytes() == basic.as_bytes());
    in_header
        || form
            .get("client_secret")
            .is_some_and(|secret| secret == CLIENT_SECRET)
}

/// The token that says who signed in, with a fault if the test wants one.
fn sign_claims(url: &str, person: &Person, nonce: &str, fault: Fault) -> String {
    let now = Utc::now().timestamp();
    let mut claims = json!({
        "iss": url,
        "aud": if fault == Fault::WrongAudience { "another-client" } else { CLIENT_ID },
        "sub": person.subject.to_string(),
        "email": person.email,
        "nonce": if fault == Fault::WrongNonce { "an-earlier-one" } else { nonce },
        "iat": now,
        "exp": now + 60,
    });
    if let Some(is_checked) = person.is_email_checked {
        claims["email_verified"] = is_checked.into();
    }
    let encode = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let text = format!(
        "{}.{}",
        encode(&json!({"alg": "EdDSA", "kid": "1"})),
        encode(&claims)
    );
    let key = SigningKey::from_bytes(if fault == Fault::WrongKey {
        &[8; 32]
    } else {
        &KEY
    });
    format!(
        "{text}.{}",
        URL_SAFE_NO_PAD.encode(key.sign(text.as_bytes()).to_bytes())
    )
}

/// The account, as GitHub tells it.
async fn get_account(State(provider): State<Arc<Provider>>) -> Json<Value> {
    Json(json!({"id": provider.now.lock().expect("no panic").0.subject, "login": "someone"}))
}

/// The emails of the account, as GitHub lists them.
async fn list_emails(State(provider): State<Arc<Provider>>) -> Json<Value> {
    let person = provider.now.lock().expect("no panic").0.clone();
    let is_checked = person.is_email_checked == Some(true);
    Json(json!([
        {"email": "second@example.com", "primary": false, "verified": true},
        {"email": person.email, "primary": true, "verified": is_checked},
    ]))
}
