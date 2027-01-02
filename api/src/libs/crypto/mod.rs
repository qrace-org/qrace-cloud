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

//! How what a cloud keeps is encrypted: with ciphers of well-known libraries, and none of its own.
//!
//! Whoever encrypts something labels it with what it is and whose, and whoever opens it has to give the same label. So
//! nothing that is encrypted can be put in place of something else.

mod code;
mod job_key;
mod key;
mod key_pair;
mod key_ring;
mod passphrase;
mod sealed_file;

pub use job_key::{JobKey, JobPart};
pub use key::{Key, NotOpened};
pub use key_pair::{KeyPair, PublicKey};
pub use key_ring::KeyRing;
pub use passphrase::{count_letters, generate_salt, stretch};
pub use sealed_file::{SealedFile, SealedReader};
