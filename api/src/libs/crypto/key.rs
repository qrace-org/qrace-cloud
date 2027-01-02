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

//! A key that both encrypts and opens.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

use super::code::write_code;

/// How many bytes a key has.
pub(super) const KEY_BYTES: usize = 32;
/// Long enough to be random: no two are the same, however much a key encrypts.
pub(super) const NONCE_BYTES: usize = 24;
/// What tells whether something has changed, at its end.
pub(super) const TAG_BYTES: usize = 16;

/// A key that both encrypts and opens, with XChaCha20-Poly1305. It is gone from memory once it is dropped.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(Zeroizing<[u8; KEY_BYTES]>);

/// Why something encrypted is not opened: the key or the label is another, or somebody changed it.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("it cannot be decrypted")]
pub struct NotOpened;

impl Key {
    /// The key that a random secret gives for a purpose. It says nothing of the secret, nor of its keys for other purposes.
    ///
    /// A secret that people choose is stretched with [`stretch`](super::stretch) instead.
    #[must_use]
    pub fn derive(secret: &[u8], purpose: &str) -> Self {
        let mut bytes = Zeroizing::new([0; KEY_BYTES]);
        Hkdf::<Sha256>::new(None, secret)
            .expand(purpose.as_bytes(), bytes.as_mut())
            .expect("a key is short enough for HKDF");
        Self(bytes)
    }

    /// Makes a key that nobody else has.
    #[must_use]
    pub fn generate() -> Self {
        let mut bytes = Zeroizing::new([0; KEY_BYTES]);
        getrandom::fill(bytes.as_mut()).expect("the system has random numbers");
        Self(bytes)
    }

    /// Encrypts another key, as [`Key::seal`] does.
    #[must_use]
    pub fn seal_key(&self, key: &Self, label: &str) -> String {
        self.seal(key.0.as_ref(), label)
    }

    /// Opens a key that was encrypted with [`Key::seal_key`].
    ///
    /// # Errors
    ///
    /// Fails if this key or the label is another.
    pub fn open_key(&self, sealed: &str, label: &str) -> Result<Self, NotOpened> {
        Self::read(&self.open(sealed, label)?)
    }

    /// The code of a key, which two people compare to know that they have the same one.
    #[must_use]
    pub fn write_code(&self) -> String {
        write_code(self.0.as_ref(), "the code of a key")
    }

    /// The key that has these bytes, if they are as many as a key has.
    pub(super) fn read(bytes: &[u8]) -> Result<Self, NotOpened> {
        let bytes = bytes.try_into().map_err(|_| NotOpened)?;
        Ok(Self(Zeroizing::new(bytes)))
    }

    /// The bytes of the key.
    pub(super) fn as_bytes(&self) -> &[u8] {
        self.0.as_ref()
    }

    /// The key that has these bytes.
    pub(super) fn from_bytes(bytes: Zeroizing<[u8; KEY_BYTES]>) -> Self {
        Self(bytes)
    }

    /// Encrypts something, as text. The label says what it is and whose, and is needed to open it.
    #[must_use]
    pub fn seal(&self, content: &[u8], label: &str) -> String {
        URL_SAFE_NO_PAD.encode(self.seal_bytes(content, label))
    }

    /// Opens what was encrypted with this key and this label.
    ///
    /// # Errors
    ///
    /// Fails if it was not, or if it has changed since.
    pub fn open(&self, sealed: &str, label: &str) -> Result<Zeroizing<Vec<u8>>, NotOpened> {
        let sealed = URL_SAFE_NO_PAD.decode(sealed).map_err(|_| NotOpened)?;
        self.open_bytes(&sealed, label)
    }

    /// Encrypts something as [`Key::seal`] does, but not as text.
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

    /// Opens what was encrypted with [`Key::seal_bytes`].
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

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(&(*self.0).into())
    }
}

// Written by hand, so that no log ever has a key.
impl fmt::Debug for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Key")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABEL: &str = "a letter of ada";

    #[test]
    fn what_is_sealed_opens_with_its_key_and_its_label_alone() {
        let key = Key::derive(b"secret", "letters");
        let sealed = key.seal(b"hello", LABEL);

        assert_eq!(**key.open(&sealed, LABEL).unwrap(), *b"hello");
        assert_eq!(key.open(&sealed, "a letter of eve"), Err(NotOpened));
        for other in [Key::derive(b"secret", "notes"), Key::derive(b"", "letters")] {
            assert_eq!(other.open(&sealed, LABEL), Err(NotOpened));
        }
    }

    #[test]
    fn what_has_changed_or_is_no_cipher_does_not_open() {
        let key = Key::derive(b"secret", "letters");
        let sealed = key.seal(b"hello", LABEL);
        let first = if sealed.starts_with('A') { "B" } else { "A" };

        for wrong in [
            &format!("{first}{}", &sealed[1..]),
            &sealed[..20],
            "",
            "hello!",
        ] {
            assert_eq!(key.open(wrong, LABEL), Err(NotOpened), "{wrong}");
        }
    }

    #[test]
    fn the_same_is_never_sealed_to_the_same_text() {
        let key = Key::derive(b"secret", "letters");

        assert_ne!(key.seal(b"hello", LABEL), key.seal(b"hello", LABEL));
    }
}
