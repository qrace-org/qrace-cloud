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

//! Who may use a cloud, and for what.
//!
//! A person signs in with a provider that a cloud trusts, such as their university, and is a [`User`] from then on. Users
//! work in [`Project`]s, which have time on the devices. A program shows a [`Token`] of one user, for one project.

mod calibrators;
mod clear_copies;
mod erasures;
mod error;
mod keys;
pub mod login;
mod project_keys;
mod projects;
mod requests;
mod secret;
mod sessions;
mod tokens;
mod users;

pub use calibrators::{Calibrators, Cancellation};
pub use clear_copies::ClearCopies;
pub(crate) use clear_copies::note_clear_copy;
pub use erasures::Erasures;
pub use error::AccountError;
pub use keys::{Keys, PassphraseState};
pub use project_keys::{
    Conversion, Encryption, LostProject, Member, Obstacle, OpenProject, ProjectKeys, WaitingMember,
};
pub use projects::{Project, ProjectChange, Projects};
pub use requests::{BookingWish, Decision, Request, RequestFilter, RequestStatus, Requests, Wish};
pub use secret::{generate_secret, hash_secret};
pub use sessions::Sessions;
pub use tokens::{Token, TokenOwner, Tokens};
pub use users::{Identity, User, UserChange, Users};
