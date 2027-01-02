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

//! Short codes of keys, which two people compare.

use hkdf::Hkdf;
use sha2::Sha256;

/// Digits and letters that are not mistaken for each other.
const LETTERS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
/// How many letters a code has. With 5 bits each, nobody finds another key that has the same.
const LENGTH: usize = 16;
/// How many of them stand together.
const GROUP: usize = 4;

/// The code of a key. It is another for each purpose, and says nothing of a key that is secret.
pub(super) fn write_code(key: &[u8], purpose: &str) -> String {
    let mut bytes = [0_u8; LENGTH];
    Hkdf::<Sha256>::new(None, key)
        .expand(purpose.as_bytes(), &mut bytes)
        .expect("a code is short enough for HKDF");
    let letters: Vec<char> = bytes
        .iter()
        .map(|byte| char::from(LETTERS[usize::from(byte % 32)]))
        .collect();
    let groups: Vec<String> = letters.chunks(GROUP).map(|g| g.iter().collect()).collect();
    groups.join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_that_of_one_key_for_one_purpose() {
        let code = write_code(b"key", "a user");

        assert_eq!(code.len(), 19);
        assert_eq!(code, write_code(b"key", "a user"));
        assert_ne!(code, write_code(b"key", "a project"));
        assert_ne!(code, write_code(b"yek", "a user"));
    }
}
