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
    /// Reads the key of a PEM file, or makes one and writes it there if there is no such file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written, or holds no good key.
    pub fn read_or_make(file: &Path) -> Result<Self, KeyError> {
        let private = match fs::read_to_string(file) {
            Ok(pem) => {
                let key = RsaPrivateKey::from_pkcs8_pem(&pem);
                check_size(key.map_err(|error| error.to_string()))
                    .map_err(|reason| KeyError::Unreadable(file.to_owned(), reason))?
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => make_key(file)?,
            Err(error) => return Err(KeyError::File(file.to_owned(), error)),
        };
        let public_pem = private
            .to_public_key()
            .to_public_key_pem(LineEnding::LF)
            .map_err(|error| KeyError::Make(error.to_string()))?;
        Ok(Self {
            private,
            public_pem,
        })
    }

    /// The public half, in PEM, which the backends of the devices need.
    #[must_use]
    pub fn public_pem(&self) -> &str {
        &self.public_pem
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

    /// Decrypts what a backend encrypted for this cloud, in base64. None if it is of no use.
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
    /// Reads the key of a PEM file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, or holds no good key.
    pub fn read(file: &Path) -> Result<Self, KeyError> {
        let pem =
            fs::read_to_string(file).map_err(|error| KeyError::File(file.to_owned(), error))?;
        let key = RsaPublicKey::from_public_key_pem(&pem).map_err(|error| error.to_string());
        check_size(key)
            .map(Self)
            .map_err(|reason| KeyError::Unreadable(file.to_owned(), reason))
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

/// The scheme of every signature between a cloud and a backend: PSS with the longest salt that fits.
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

        let public = folder.path().join("public.pem");
        fs::write(&public, made.public_pem()).unwrap();
        let public = DeviceKey::read(&public).unwrap();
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

        for error in [
            CloudKey::read_or_make(&file).unwrap_err(),
            DeviceKey::read(&file).unwrap_err(),
        ] {
            assert!(error.to_string().contains("key.pem"), "{error}");
        }
    }
}
