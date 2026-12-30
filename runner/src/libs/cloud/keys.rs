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

//! RSA keys: RSA-PSS signatures with SHA-256 and the longest salt the key allows, and
//! RSA-OAEP encryption with SHA-256

use std::fs;
use std::path::Path;

use aes::cipher::block_padding::Pkcs7;
use aes::cipher::{BlockDecryptMut, KeyIvInit};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use md5::Md5;
use rsa::pkcs1::{DecodeRsaPrivateKey, DecodeRsaPublicKey};
use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePublicKey, LineEnding};
use rsa::traits::PublicKeyParts;
use rsa::{Oaep, Pss, RsaPrivateKey, RsaPublicKey};
use sha2::{Digest, Sha256};

/// Why a key could not be used
#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error("{path}: {error}")]
    Io { path: String, error: std::io::Error },
    #[error("Could not deserialize key data: {0}")]
    Invalid(String),
    #[error("Password was not given but private key is encrypted")]
    PasswordMissing,
    #[error("Password was given but private key is not encrypted.")]
    PasswordUnwanted,
    #[error("Bad decrypt. Incorrect password?")]
    PasswordWrong,
    #[error("RSA failed: {0}")]
    Rsa(#[from] rsa::Error),
}

/// This runner's private key
#[derive(Debug, Clone)]
pub struct PrivateKey(RsaPrivateKey);

/// The public key of the cloud, or of this runner
#[derive(Debug, Clone)]
pub struct PublicKey(RsaPublicKey);

impl PrivateKey {
    /// Reads the key of a PEM file, with its password if it is encrypted
    pub fn load(path: &Path, password: Option<&[u8]>) -> Result<Self, KeyError> {
        Self::from_pem(&read_pem_file(path)?, password)
    }

    /// Reads a key in PKCS#8 or in the traditional PEM of PKCS#1, encrypted or not
    pub fn from_pem(pem: &str, password: Option<&[u8]>) -> Result<Self, KeyError> {
        let pem = pem.trim_start();
        if pem.starts_with("-----BEGIN ENCRYPTED PRIVATE KEY-----") {
            return Self::from_encrypted_pkcs8(pem, password);
        }
        if pem.starts_with("-----BEGIN RSA PRIVATE KEY-----") {
            if pem.contains("Proc-Type: 4,ENCRYPTED") {
                return Self::from_encrypted_pkcs1(pem, password);
            }
            let key = RsaPrivateKey::from_pkcs1_pem(pem).map_err(to_invalid);
            return Self::from_unencrypted(key, password);
        }
        let key = RsaPrivateKey::from_pkcs8_pem(pem).map_err(to_invalid);
        Self::from_unencrypted(key, password)
    }

    /// The signature of the message, in base64
    pub fn sign(&self, message: &[u8]) -> Result<String, KeyError> {
        let signature = self.0.sign_with_rng(
            &mut rand::rngs::OsRng,
            get_pss(&self.0),
            &Sha256::digest(message),
        )?;
        Ok(STANDARD.encode(signature))
    }

    /// Decrypts what was encrypted with the public key
    pub fn decrypt(&self, encrypted: &[u8]) -> Result<Vec<u8>, KeyError> {
        Ok(self
            .0
            .decrypt_blinded(&mut rand::rngs::OsRng, Oaep::new::<Sha256>(), encrypted)?)
    }

    /// The key that verifies this key's signatures
    pub fn public_key(&self) -> PublicKey {
        PublicKey(self.0.to_public_key())
    }

    /// A key of an encrypted PKCS#8 PEM
    fn from_encrypted_pkcs8(pem: &str, password: Option<&[u8]>) -> Result<Self, KeyError> {
        let password = password.ok_or(KeyError::PasswordMissing)?;
        RsaPrivateKey::from_pkcs8_encrypted_pem(pem, password)
            .map(Self)
            .map_err(refuse_password)
    }

    /// A key of an encrypted PKCS#1 PEM
    fn from_encrypted_pkcs1(pem: &str, password: Option<&[u8]>) -> Result<Self, KeyError> {
        let password = password.ok_or(KeyError::PasswordMissing)?;
        let der = decrypt_traditional(pem, password)?;
        RsaPrivateKey::from_pkcs1_der(&der)
            .map(Self)
            .map_err(refuse_password)
    }

    /// A key read without a password, refused if one was given for it
    fn from_unencrypted(
        key: Result<RsaPrivateKey, KeyError>,
        password: Option<&[u8]>,
    ) -> Result<Self, KeyError> {
        match password {
            Some(password) if !password.is_empty() => Err(KeyError::PasswordUnwanted),
            _ => key.map(Self),
        }
    }
}

impl PublicKey {
    /// Reads the key of a PEM file
    pub fn load(path: &Path) -> Result<Self, KeyError> {
        Self::from_pem(&read_pem_file(path)?)
    }

    /// Reads a key of a PKCS#1 PEM or of a `PUBLIC KEY` PEM
    pub fn from_pem(pem: &str) -> Result<Self, KeyError> {
        let pem = pem.trim_start();
        let key = if pem.starts_with("-----BEGIN RSA PUBLIC KEY-----") {
            RsaPublicKey::from_pkcs1_pem(pem).map_err(to_invalid)
        } else {
            RsaPublicKey::from_public_key_pem(pem).map_err(to_invalid)
        };
        key.map(Self)
    }

    /// The key as a `PUBLIC KEY` PEM
    pub fn to_pem(&self) -> Result<String, KeyError> {
        self.0.to_public_key_pem(LineEnding::LF).map_err(to_invalid)
    }

    /// The SHA-256 of the key in hex digits, by which a person or a cloud knows it again
    pub fn fingerprint(&self) -> Result<String, KeyError> {
        let der = self.0.to_public_key_der().map_err(to_invalid)?;
        let digest = Sha256::digest(der.as_bytes());
        Ok(format!("{digest:x}"))
    }

    /// How long the key is
    pub fn bit_count(&self) -> usize {
        self.0.n().bits()
    }

    /// Whether the signature, in base64 and with the longest salt, is the message's
    pub fn verify(&self, message: &[u8], signature: &str) -> bool {
        self.verify_with(get_pss(&self.0), message, signature)
    }

    /// Whether the signature, in base64 and with a salt as long as a SHA-256 digest, as most
    /// libraries make it, is the message's
    pub fn verify_short_salt(&self, message: &[u8], signature: &str) -> bool {
        self.verify_with(Pss::new::<Sha256>(), message, signature)
    }

    /// Whether the signature, in base64, is the message's in the scheme
    fn verify_with(&self, scheme: Pss, message: &[u8], signature: &str) -> bool {
        let Some(signature) = decode_base64(signature) else {
            return false;
        };
        signature.len() == self.0.size()
            && self
                .0
                .verify(scheme, &Sha256::digest(message), &signature)
                .is_ok()
    }

    /// Encrypts the message for the private key's owner, and writes it in base64
    pub fn encrypt(&self, message: &[u8]) -> Result<String, KeyError> {
        let encrypted = self
            .0
            .encrypt(&mut rand::rngs::OsRng, Oaep::new::<Sha256>(), message)?;
        Ok(STANDARD.encode(encrypted))
    }
}

/// Reads a key's file, naming it in the error if it cannot be read
fn read_pem_file(path: &Path) -> Result<String, KeyError> {
    fs::read_to_string(path).map_err(|error| KeyError::Io {
        path: path.display().to_string(),
        error,
    })
}

/// The error of a key that cannot be read
fn to_invalid(error: impl std::fmt::Display) -> KeyError {
    KeyError::Invalid(error.to_string())
}

/// The error of a key that its password does not open, whatever failed
fn refuse_password<E>(_: E) -> KeyError {
    KeyError::PasswordWrong
}

/// The signature scheme of a key
fn get_pss(key: &impl PublicKeyParts) -> Pss {
    Pss::new_with_salt::<Sha256>(get_max_salt_length(key))
}

/// The salt that leaves no room for padding in the key's signatures
fn get_max_salt_length(key: &impl PublicKeyParts) -> usize {
    let encoded_length = (key.n().bits() - 1).div_ceil(8);
    encoded_length.saturating_sub(<Sha256 as Digest>::output_size() + 2)
}

/// Reads base64 as Python's `b64decode`, which skips what is not of its alphabet
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let kept: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
        .collect();
    STANDARD.decode(kept).ok()
}

/// Decrypts a traditional PEM, whose key OpenSSL derives from the password with MD5
fn decrypt_traditional(pem: &str, password: &[u8]) -> Result<Vec<u8>, KeyError> {
    let (name, iv, body) = read_encrypted_pem(pem)?;
    let data = STANDARD.decode(body).map_err(to_invalid)?;
    let key = derive_key(password, &iv, get_key_length(name)?);
    decrypt_cbc(name, &key, &iv, data)
}

/// The cipher's name, the initialisation vector and the base64 body of an encrypted PEM
fn read_encrypted_pem(pem: &str) -> Result<(&str, Vec<u8>, String), KeyError> {
    let mut cipher = None;
    let mut body = String::new();
    for line in pem.lines().map(str::trim) {
        if let Some(info) = line.strip_prefix("DEK-Info:") {
            cipher = info.trim().split_once(',');
        } else if !line.is_empty() && !line.starts_with("-----") && !line.contains(':') {
            body.push_str(line);
        }
    }
    let (name, iv) = cipher.ok_or_else(|| to_invalid("an encrypted key without DEK-Info"))?;
    let iv = match read_hex(iv) {
        Some(iv) if iv.len() >= 8 => iv,
        _ => return Err(to_invalid("a bad initialisation vector")),
    };
    Ok((name, iv, body))
}

/// The bytes written as pairs of hex digits
fn read_hex(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for index in 0..text.len() / 2 {
        let pair = text.get(2 * index..2 * index + 2)?;
        bytes.push(u8::from_str_radix(pair, 16).ok()?);
    }
    Some(bytes)
}

/// The bytes of a key of the cipher
fn get_key_length(cipher_name: &str) -> Result<usize, KeyError> {
    match cipher_name {
        "AES-128-CBC" => Ok(16),
        "AES-192-CBC" | "DES-EDE3-CBC" => Ok(24),
        "AES-256-CBC" => Ok(32),
        other => Err(to_invalid(format!("the cipher {other} is not supported"))),
    }
}

/// The key that OpenSSL's `EVP_BytesToKey` makes of the password, salted with the start of
/// the initialisation vector
fn derive_key(password: &[u8], iv: &[u8], key_length: usize) -> Vec<u8> {
    let mut key = Vec::new();
    let mut digest = Vec::new();
    while key.len() < key_length {
        digest = Md5::new()
            .chain_update(&digest)
            .chain_update(password)
            .chain_update(&iv[..8])
            .finalize()
            .to_vec();
        key.extend_from_slice(&digest);
    }
    key.truncate(key_length);
    key
}

/// Decrypts the data with the named cipher in CBC mode
fn decrypt_cbc(
    cipher_name: &str,
    key: &[u8],
    iv: &[u8],
    mut data: Vec<u8>,
) -> Result<Vec<u8>, KeyError> {
    // a macro, as each cipher is a type of its own
    macro_rules! decrypt {
        ($cipher:ty) => {
            cbc::Decryptor::<$cipher>::new_from_slices(key, iv)
                .map_err(to_invalid)?
                .decrypt_padded_mut::<Pkcs7>(&mut data)
                .map_err(refuse_password)?
                .len()
        };
    }
    let length = match cipher_name {
        "AES-128-CBC" => decrypt!(aes::Aes128),
        "AES-192-CBC" => decrypt!(aes::Aes192),
        "AES-256-CBC" => decrypt!(aes::Aes256),
        _ => decrypt!(des::TdesEde3),
    };
    data.truncate(length);
    Ok(data)
}
