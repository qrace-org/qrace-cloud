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

//! Keys from what people remember.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use super::key::{KEY_BYTES, Key};

/// What one try of a passphrase costs, whoever makes it: the second choice of RFC 9106, for a server that has other work. It is
/// in one lane, as the cloud gives it one thread, and more would only help who tries many.
const KIBIBYTES: u32 = 64 * 1024;
const ROUNDS: u32 = 3;
const LANES: u32 = 1;

/// Makes what is mixed into a passphrase, so that nobody can try passphrases on two users at once. It is no secret.
#[must_use]
pub fn generate_salt() -> String {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).expect("the system has random numbers");
    URL_SAFE_NO_PAD.encode(bytes)
}

/// How many letters a passphrase has, as it was typed or as it is stretched, whichever is less.
#[must_use]
pub fn count_letters(passphrase: &str) -> usize {
    passphrase.nfkc().count().min(passphrase.chars().count())
}

/// The key that a passphrase gives with a salt, by Argon2id. It takes a good part of a second and 64 MiB, so it is not for a
/// thread that others wait for.
#[must_use]
pub fn stretch(passphrase: &str, salt: &str) -> Key {
    // One keyboard writes é as one letter, and another as two.
    let passphrase = Zeroizing::new(passphrase.nfkc().collect::<String>());
    let params = Params::new(KIBIBYTES, ROUNDS, LANES, Some(KEY_BYTES))
        .expect("what it costs is in the limits of Argon2");
    let mut bytes = Zeroizing::new([0; KEY_BYTES]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(passphrase.as_bytes(), salt.as_bytes(), bytes.as_mut())
        .expect("a passphrase and a salt are in the limits of Argon2");
    Key::from_bytes(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passphrase_gives_the_same_key_with_the_same_salt_alone() {
        let salt = generate_salt();
        let sealed = stretch("caf\u{e9} au lait", &salt).seal(b"hello", "a letter");

        for (passphrase, salt, is_expected) in [
            ("caf\u{e9} au lait", salt.clone(), true),
            ("cafe\u{301} au lait", salt.clone(), true),
            ("cafe au lait", salt.clone(), false),
            ("caf\u{e9} au lait", generate_salt(), false),
        ] {
            let opened = stretch(passphrase, &salt).open(&sealed, "a letter");
            assert_eq!(opened.is_ok(), is_expected, "{passphrase}");
        }
    }
}
