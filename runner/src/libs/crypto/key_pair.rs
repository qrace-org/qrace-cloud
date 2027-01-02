// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The pair of keys that the cloud gives this runner the keys of jobs with

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hpke::aead::ChaCha20Poly1305;
use hpke::kdf::HkdfSha256;
use hpke::kem::X25519HkdfSha256;
use hpke::{
    Deserializable, Kem, OpModeR, OpModeS, Serializable, single_shot_open, single_shot_seal,
};
use zeroize::{Zeroize, Zeroizing};

use crate::libs::crypto::key::{Key, NotOpened};

/// How many bytes come before what is encrypted for a public key
const ENCAPSULATED_BYTES: usize = 32;

/// A private key and its public one, of X25519. `qrace-runner start` makes it anew and keeps it in
/// memory only, so that what is on the disk opens nothing once the runner has stopped
#[derive(Clone)]
pub struct KeyPair {
    private: <X25519HkdfSha256 as Kem>::PrivateKey,
    public: String,
}

impl KeyPair {
    /// Makes a pair that nobody else has
    pub fn generate() -> Self {
        let (private, _) = X25519HkdfSha256::gen_keypair();
        Self::from_private(private)
    }

    /// The private key as a line of text, for the processes of this runner alone
    pub fn write_private(&self) -> Zeroizing<String> {
        let mut private = self.private.to_bytes();
        let text = Zeroizing::new(URL_SAFE_NO_PAD.encode(&private[..]));
        private[..].zeroize();
        text
    }

    /// The pair of a private key that [`KeyPair::write_private`] wrote
    pub fn read_private(text: &str) -> Result<Self, NotOpened> {
        let private = Zeroizing::new(URL_SAFE_NO_PAD.decode(text).map_err(|_| NotOpened)?);
        let private = Deserializable::from_bytes(&private).map_err(|_| NotOpened)?;
        Ok(Self::from_private(private))
    }

    /// The key that everyone may know, as text
    pub fn public(&self) -> &str {
        &self.public
    }

    /// Opens a key that the cloud encrypted for this pair with the label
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

    /// Encrypts a key for this pair, as the cloud does
    pub fn seal_key(&self, key: &Key, label: &str) -> Result<String, NotOpened> {
        let public = X25519HkdfSha256::sk_to_pk(&self.private);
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

    /// The pair of a private key
    fn from_private(private: <X25519HkdfSha256 as Kem>::PrivateKey) -> Self {
        let public = X25519HkdfSha256::sk_to_pk(&private).to_bytes();
        Self {
            private,
            public: URL_SAFE_NO_PAD.encode(public),
        }
    }
}

impl fmt::Debug for KeyPair {
    /// Writes the public key alone
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("KeyPair")
            .field(&self.public)
            .finish()
    }
}
