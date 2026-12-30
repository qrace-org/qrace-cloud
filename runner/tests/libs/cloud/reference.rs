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

//! What Rust signs, encrypts, reads and issues, and what the Python backend signed,
//! encrypted, wrote and issued, recorded in tests/fixtures/reference/cloud, with the keys of
//! tests/fixtures

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use qrace_runner::libs::cloud::{KeyError, PrivateKey, PublicKey};
use serde_json::Value;

use crate::utils::cloud::{fixture, private_key};

const MESSAGE: &str = "user|nonce|1.5|true|GET|/é";

/// What the Python backend made
fn python(name: &str) -> String {
    let text = std::fs::read_to_string(fixture("reference/cloud/vectors.json")).unwrap();
    let vectors: Value = serde_json::from_str(&text).unwrap();
    vectors[name].as_str().unwrap().to_owned()
}

#[test]
fn signatures_verify() {
    let ours = private_key("private-runner-key.pem")
        .sign(MESSAGE.as_bytes())
        .unwrap();
    let our_key = PublicKey::load(&fixture("public-runner-key.pem")).unwrap();
    let their_key = PublicKey::load(&fixture("cloud_public_key.pem")).unwrap();
    let theirs = python("signature");

    assert!(our_key.verify(MESSAGE.as_bytes(), &ours));
    assert!(their_key.verify(MESSAGE.as_bytes(), &theirs));
    assert!(!their_key.verify(b"another message", &theirs));
}

#[test]
fn a_signature_of_a_shorter_salt_is_refused() {
    let public_key = PublicKey::load(&fixture("cloud_public_key.pem")).unwrap();

    assert!(!public_key.verify(MESSAGE.as_bytes(), &python("short_salt_signature")));
}

#[test]
fn a_signature_that_openssl_made_with_a_short_salt_verifies_as_one() {
    let public_key = PublicKey::load(&fixture("client_public_key.pem")).unwrap();
    let signature = std::fs::read_to_string(fixture("client_signature.txt")).unwrap();

    assert!(public_key.verify_short_salt(b"signed by openssl", &signature));
    assert!(!public_key.verify_short_salt(b"another message", &signature));
    assert!(!public_key.verify(b"signed by openssl", &signature));
}

#[test]
fn encrypted_tokens_decrypt() {
    let private_key = private_key("cloud_private_key.pem");
    let ours = PublicKey::load(&fixture("cloud_public_key.pem"))
        .unwrap()
        .encrypt(MESSAGE.as_bytes())
        .unwrap();

    for encrypted in [ours, python("encrypted")] {
        let read = private_key
            .decrypt(&STANDARD.decode(encrypted).unwrap())
            .unwrap();
        assert_eq!(read, MESSAGE.as_bytes());
    }
}

#[test]
fn encrypted_and_traditional_keys_are_read() {
    let public_key = PublicKey::load(&fixture("public-runner-key.pem")).unwrap();

    for (name, password) in [
        ("pkcs8.pem", None),
        ("pkcs8-encrypted.pem", Some("pass word")),
        ("traditional.pem", None),
        ("traditional-encrypted.pem", Some("pass word")),
    ] {
        let file = fixture(&format!("reference/cloud/{name}"));
        let key = PrivateKey::load(&file, password.map(str::as_bytes))
            .unwrap_or_else(|error| panic!("{name}: {error}"));

        assert!(public_key.verify(b"m", &key.sign(b"m").unwrap()), "{name}");
        let wrong = PrivateKey::load(&file, Some(b"wrong"));
        assert!(wrong.is_err(), "{name}");
        if password.is_some() {
            let missing = PrivateKey::load(&file, None);
            assert!(matches!(missing, Err(KeyError::PasswordMissing)), "{name}");
        }
    }
}
