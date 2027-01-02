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
use hpke::aead::ChaCha20Poly1305;
use hpke::kdf::HkdfSha256;
use hpke::kem::X25519HkdfSha256;
use hpke::{
    Deserializable, Kem, OpModeR, OpModeS, Serializable, single_shot_open, single_shot_seal,
};
use zeroize::Zeroizing;

use super::code::write_code;
use super::key::{Key, NotOpened};

/// How many bytes come before what is encrypted for a public key.
const ENCAPSULATED_BYTES: usize = 32;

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

    /// The key that the private key gives for a purpose, as [`Key::derive`] does.
    #[must_use]
    pub fn derive(&self, purpose: &str) -> Key {
        let private = Zeroizing::new(self.private.to_bytes());
        Key::derive(&private, purpose)
    }

    /// Opens a key that was encrypted with [`PublicKey::seal_key`].
    ///
    /// # Errors
    ///
    /// Fails if it was encrypted for another pair, or if the label is another.
    pub fn open_key(&self, sealed: &str, label: &str) -> Result<Key, NotOpened> {
        let sealed = URL_SAFE_NO_PAD.decode(sealed).map_err(|_| NotOpened)?;
        let (encapsulated, encrypted) = sealed
            .split_at_checked(ENCAPSULATED_BYTES)
            .ok_or(NotOpened)?;
        let encapsulated = Deserializable::from_bytes(encapsulated).map_err(|_| NotOpened)?;
        let opened = single_shot_open::<ChaCha20Poly1305, HkdfSha256, X25519HkdfSha256>(
            &OpModeR::Base,
            &self.private,
            &encapsulated,
            label.as_bytes(),
            encrypted,
            &[],
        );
        Key::read(&Zeroizing::new(opened.map_err(|_| NotOpened)?))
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

    /// Encrypts a key so that only the private key opens it. The label is as for [`Key::seal`], but it does not say who did it.
    ///
    /// # Errors
    ///
    /// Fails if this is no public key.
    pub fn seal_key(&self, key: &Key, label: &str) -> Result<String, NotOpened> {
        let public = URL_SAFE_NO_PAD.decode(&self.0).map_err(|_| NotOpened)?;
        let public = Deserializable::from_bytes(&public).map_err(|_| NotOpened)?;
        let sealed = single_shot_seal::<ChaCha20Poly1305, HkdfSha256, X25519HkdfSha256>(
            &OpModeS::Base,
            &public,
            label.as_bytes(),
            key.as_bytes(),
            &[],
        );
        let (encapsulated, encrypted) = sealed.map_err(|_| NotOpened)?;
        Ok(URL_SAFE_NO_PAD.encode([&encapsulated.to_bytes()[..], &encrypted].concat()))
    }

    /// The code of the key, which two people compare to know that it is the right one.
    #[must_use]
    pub fn write_code(&self) -> String {
        write_code(self.0.as_bytes(), "the code of a public key")
    }
}

// Written by hand, so that no log ever has the private key.
impl From<String> for PublicKey {
    /// Takes the text of a key as it is. One that is none encrypts nothing.
    fn from(text: String) -> Self {
        Self(text)
    }
}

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
    fn a_key_for_a_pair_is_opened_by_that_pair_only() {
        let (ada, eve) = (KeyPair::generate(), KeyPair::generate());
        let key = Key::generate();
        let sealed = ada.public().seal_key(&key, "for ada").unwrap();

        assert!(ada.open_key(&sealed, "for ada").unwrap() == key);
        assert!(eve.open_key(&sealed, "for ada").is_err());
        assert!(ada.open_key(&sealed, "for eve").is_err());
        let none = PublicKey::from("none".to_owned());
        assert!(none.seal_key(&key, "for ada").is_err());
    }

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
