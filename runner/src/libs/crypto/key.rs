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

//! A key that both encrypts and opens

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

/// How many bytes a key has
pub(super) const KEY_BYTES: usize = 32;
/// Long enough to be random: no two are the same, however much a key encrypts
pub(super) const NONCE_BYTES: usize = 24;
/// What the cipher adds to know a change by
pub(super) const TAG_BYTES: usize = 16;

/// A key that both encrypts and opens, with XChaCha20-Poly1305. It is gone from memory once it is
/// dropped
#[derive(Clone, PartialEq, Eq)]
pub struct Key(Zeroizing<[u8; KEY_BYTES]>);

/// Why something encrypted is not opened: the key or the label is another, or somebody changed it
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("it cannot be decrypted")]
pub struct NotOpened;

impl Key {
    /// The key that has these bytes, if they are as many as a key has
    pub fn read(bytes: &[u8]) -> Result<Self, NotOpened> {
        let bytes = bytes.try_into().map_err(|_| NotOpened)?;
        Ok(Self(Zeroizing::new(bytes)))
    }

    /// Encrypts something, as text. The label says what it is and whose, and is needed to open it
    pub fn seal(&self, content: &[u8], label: &str) -> String {
        URL_SAFE_NO_PAD.encode(self.seal_bytes(content, label))
    }

    /// Opens what [`Key::seal`] encrypted with this label
    pub fn open(&self, sealed: &str, label: &str) -> Result<Zeroizing<Vec<u8>>, NotOpened> {
        let sealed = URL_SAFE_NO_PAD.decode(sealed).map_err(|_| NotOpened)?;
        self.open_bytes(&sealed, label)
    }

    /// Encrypts something as [`Key::seal`] does, as bytes
    pub(super) fn seal_bytes(&self, content: &[u8], label: &str) -> Vec<u8> {
        let mut nonce = [0; NONCE_BYTES];
        getrandom::fill(&mut nonce).expect("the system has random numbers");
        let payload = Payload {
            msg: content,
            aad: label.as_bytes(),
        };
        let encrypted = self
            .cipher()
            .encrypt(&XNonce::from(nonce), payload)
            .expect("no content is too long for the cipher");
        [&nonce[..], &encrypted].concat()
    }

    /// Opens what [`Key::seal_bytes`] encrypted with this label
    pub(super) fn open_bytes(
        &self,
        sealed: &[u8],
        label: &str,
    ) -> Result<Zeroizing<Vec<u8>>, NotOpened> {
        let (nonce, encrypted) = sealed.split_first_chunk().ok_or(NotOpened)?;
        let payload = Payload {
            msg: encrypted,
            aad: label.as_bytes(),
        };
        let content = self
            .cipher()
            .decrypt(&XNonce::from(*nonce), payload)
            .map_err(|_| NotOpened)?;
        Ok(Zeroizing::new(content))
    }

    /// The bytes of the key
    pub(super) fn as_bytes(&self) -> &[u8] {
        self.0.as_ref()
    }

    /// The cipher of this key
    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(&(*self.0).into())
    }
}

impl fmt::Debug for Key {
    /// Writes no byte of the key
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Key")
    }
}
