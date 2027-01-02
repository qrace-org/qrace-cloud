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

//! How a job of an encrypted project is kept: with its own key, which the cloud gives this runner for
//! as long as it runs. The cloud does the same with the same words, in `api/src/libs/crypto`

mod job_key;
mod key;
mod key_pair;
mod sealed_file;

pub use job_key::{JobKey, JobPart};
pub use key::{Key, NotOpened};
pub use key_pair::KeyPair;
