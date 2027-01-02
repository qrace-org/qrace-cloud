// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! A pair of keys, one of which everyone may know.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hpke::kem::X25519HkdfSha256;
use hpke::{Deserializable, Kem, Serializable};
use zeroize::Zeroizing;

use super::key::{Key, NotOpened};

/// A private key and its public one, of X25519.
#[derive(Clone)]
pub struct KeyPair {
    private: <X25519HkdfSha256 as Kem>::PrivateKey,
    public: PublicKey,
}

/// The key of a pair that everyone may know, as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKey(String);

impl KeyPair {
    /// Makes a pair that nobody else has.
    #[must_use]
    pub fn generate() -> Self {
        let (private, _) = X25519HkdfSha256::gen_keypair();
        Self::from_private(private)
    }

    /// Encrypts the private key, as [`Key::seal`] does.
    #[must_use]
    pub fn seal_with(&self, key: &Key, label: &str) -> String {
        let private = Zeroizing::new(self.private.to_bytes());
        key.seal(&private, label)
    }

    /// Opens a private key that was encrypted with [`KeyPair::seal_with`], and finds its public one.
    ///
    /// # Errors
    ///
    /// Fails if the key or the label is another.
    pub fn open_with(key: &Key, sealed: &str, label: &str) -> Result<Self, NotOpened> {
        let private = key.open(sealed, label)?;
        let private = Deserializable::from_bytes(&private).map_err(|_| NotOpened)?;
        Ok(Self::from_private(private))
    }

    /// The key of the pair that everyone may know.
    #[must_use]
    pub fn public(&self) -> &PublicKey {
        &self.public
    }

    fn from_private(private: <X25519HkdfSha256 as Kem>::PrivateKey) -> Self {
        let public = X25519HkdfSha256::sk_to_pk(&private).to_bytes();
        Self {
            private,
            public: PublicKey(URL_SAFE_NO_PAD.encode(public)),
        }
    }
}

impl PublicKey {
    /// The key as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// Written by hand, so that no log ever has the private key.
impl fmt::Debug for KeyPair {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("KeyPair")
            .field(&self.public)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_that_is_opened_has_the_same_public_key() {
        let key = Key::derive(b"secret", "pairs");
        let pair = KeyPair::generate();
        let sealed = pair.seal_with(&key, "the pair of ada");

        let opened = KeyPair::open_with(&key, &sealed, "the pair of ada").unwrap();

        assert_eq!(opened.public(), pair.public());
        assert_ne!(KeyPair::generate().public(), pair.public());
        assert!(KeyPair::open_with(&key, &sealed, "the pair of eve").is_err());
    }
}
