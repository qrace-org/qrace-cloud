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

//! The keys by which a cloud and its devices know each other.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rsa::pkcs8::{
    DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey, LineEnding,
};
use rsa::rand_core::OsRng;
use rsa::sha2::{Digest, Sha256};
use rsa::traits::PublicKeyParts;
use rsa::{Oaep, Pss, RsaPrivateKey, RsaPublicKey};

const NEW_KEY_BITS: usize = 3072;
const MIN_KEY_BITS: usize = 2048;

/// Why a key cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error("{0} cannot be used: {1}")]
    File(PathBuf, io::Error),
    #[error("{0} holds no RSA key of at least {MIN_KEY_BITS} bits: {1}")]
    Unreadable(PathBuf, String),
    #[error("it is no RSA key of at least {MIN_KEY_BITS} bits, in PEM: {0}")]
    NoKey(String),
    #[error("no key can be made: {0}")]
    Make(String),
}

/// The key of a cloud, which signs what it asks of a device.
#[derive(Clone)]
pub struct CloudKey {
    private: RsaPrivateKey,
    public_pem: String,
}

/// The public key of a device.
#[derive(Debug, Clone)]
pub struct DeviceKey(RsaPublicKey);

impl CloudKey {
    /// Reads the key of a PEM file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, or holds no good key.
    pub fn read(file: &Path) -> Result<Self, KeyError> {
        let pem =
            fs::read_to_string(file).map_err(|error| KeyError::File(file.to_owned(), error))?;
        let key = RsaPrivateKey::from_pkcs8_pem(&pem).map_err(|error| error.to_string());
        let private =
            check_size(key).map_err(|reason| KeyError::Unreadable(file.to_owned(), reason))?;
        Self::from_private(private)
    }

    /// Reads the key of a PEM file, or makes one and writes it there if there is no such file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written, or holds no good key.
    pub fn read_or_make(file: &Path) -> Result<Self, KeyError> {
        match Self::read(file) {
            Err(KeyError::File(_, error)) if error.kind() == io::ErrorKind::NotFound => {
                Self::from_private(make_key(file)?)
            }
            key => key,
        }
    }

    fn from_private(private: RsaPrivateKey) -> Result<Self, KeyError> {
        let public_pem = private
            .to_public_key()
            .to_public_key_pem(LineEnding::LF)
            .map_err(|error| KeyError::Make(error.to_string()))?;
        Ok(Self {
            private,
            public_pem,
        })
    }

    /// The public half, in PEM, which the runners of the devices need.
    #[must_use]
    pub fn public_pem(&self) -> &str {
        &self.public_pem
    }

    /// The fingerprint of the public half, by which a person or a runner knows it again.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        get_fingerprint(&self.private.to_public_key())
    }

    /// Signs a message, in base64.
    #[must_use]
    pub fn sign(&self, message: &str) -> String {
        let digest = Sha256::digest(message);
        let signature = self
            .private
            .sign_with_rng(&mut OsRng, get_scheme(&self.private), &digest)
            .expect("a key of at least 2048 bits signs a digest");
        STANDARD.encode(signature)
    }

    /// Decrypts what a runner encrypted for this cloud, in base64. None if it is of no use.
    #[must_use]
    pub fn decrypt(&self, encrypted: &str) -> Option<String> {
        let encrypted = STANDARD.decode(encrypted).ok()?;
        let text = self
            .private
            .decrypt_blinded(&mut OsRng, Oaep::new::<Sha256>(), &encrypted)
            .ok()?;
        String::from_utf8(text).ok()
    }
}

/// Keeps the private half out of every log.
impl std::fmt::Debug for CloudKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("CloudKey")
    }
}

impl DeviceKey {
    /// Reads a key in PEM.
    ///
    /// # Errors
    ///
    /// Fails if it is no key, or not a good one.
    pub fn parse(pem: &str) -> Result<Self, KeyError> {
        let key = RsaPublicKey::from_public_key_pem(pem).map_err(|error| error.to_string());
        check_size(key).map(Self).map_err(KeyError::NoKey)
    }

    /// The key in PEM.
    #[must_use]
    pub fn to_pem(&self) -> String {
        let pem = self.0.to_public_key_pem(LineEnding::LF);
        pem.expect("a key that was read can be written")
    }

    /// The fingerprint of the key.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        get_fingerprint(&self.0)
    }

    /// Whether a signature, in base64, is the device's of a message.
    #[must_use]
    pub fn verify(&self, message: &str, signature: &str) -> bool {
        STANDARD.decode(signature).is_ok_and(|signature| {
            let digest = Sha256::digest(message);
            self.0
                .verify(get_scheme(&self.0), &digest, &signature)
                .is_ok()
        })
    }
}

/// The SHA-256 of a key in DER, in hexadecimal: `openssl pkey -pubin -in <file> -outform DER | sha256sum` gives it too.
fn get_fingerprint(key: &RsaPublicKey) -> String {
    let der = key.to_public_key_der();
    let der = der.expect("a key that was read can be written");
    format!("{:x}", Sha256::digest(der.as_bytes()))
}

/// Makes a key, in a file that only its owner may read.
fn make_key(file: &Path) -> Result<RsaPrivateKey, KeyError> {
    let to_error = |error| KeyError::File(file.to_owned(), error);
    let key = RsaPrivateKey::new(&mut OsRng, NEW_KEY_BITS)
        .map_err(|error| KeyError::Make(error.to_string()))?;
    let pem = key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|error| KeyError::Make(error.to_string()))?;
    let mut opened = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(file)
        .map_err(to_error)?;
    opened.write_all(pem.as_bytes()).map_err(to_error)?;
    opened.sync_all().map_err(to_error)?;
    Ok(key)
}

/// Refuses a key that is too short to be safe.
fn check_size<K: PublicKeyParts>(key: Result<K, String>) -> Result<K, String> {
    let key = key?;
    let bits = key.n().bits();
    if bits < MIN_KEY_BITS {
        return Err(format!("it has {bits} bits"));
    }
    Ok(key)
}

/// The scheme of every signature between a cloud and a runner: PSS with the longest salt that fits.
fn get_scheme(key: &impl PublicKeyParts) -> Pss {
    Pss::new_with_salt::<Sha256>(key.size() - Sha256::output_size() - 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_made_once_and_read_from_then_on() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("key.pem");

        let made = CloudKey::read_or_make(&file).unwrap();
        let read = CloudKey::read_or_make(&file).unwrap();

        assert_eq!(made.public_pem(), read.public_pem());
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);

        let public = DeviceKey::parse(made.public_pem()).unwrap();
        assert_eq!(public.to_pem(), made.public_pem());
        assert_eq!(public.fingerprint(), made.fingerprint());
        assert_eq!(public.fingerprint().len(), 64);
        assert!(public.verify("a message", &read.sign("a message")));
        assert!(!public.verify("another", &read.sign("a message")));
        assert!(!public.verify("a message", "no signature"));

        let secret = public
            .0
            .encrypt(&mut OsRng, Oaep::new::<Sha256>(), b"a token")
            .unwrap();
        assert_eq!(read.decrypt(&STANDARD.encode(secret)).unwrap(), "a token");
        assert_eq!(read.decrypt("bm8gc2VjcmV0"), None);
    }

    #[test]
    fn a_file_without_a_key_is_named() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("key.pem");
        fs::write(&file, "no key").unwrap();

        let error = CloudKey::read_or_make(&file).unwrap_err();

        assert!(error.to_string().contains("key.pem"), "{error}");
        assert!(DeviceKey::parse("no key").is_err());
    }
}
