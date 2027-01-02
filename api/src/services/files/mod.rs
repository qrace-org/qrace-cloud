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

//! The files of projects: circuits that the members of a project write together.
//!
//! Several may write in one file at once. Each sends its [`TextChange`]s with the revision of the file that they were made to.
//! The database puts them in order: changes to an older revision are refused, and their writer first takes in what the others
//! have changed since.

mod archive;
mod changes;
mod check;
mod conversion;
mod error;
mod file;
mod history;
mod path;
mod store;
mod text_change;
mod versions;

pub use archive::write_archive;
pub use changes::{Change, NewChanges};
pub use error::FileError;
pub use file::{File, NewFile, OpenFile};
pub use history::{PastFile, PastVersion, read_history, write_history};
pub use store::Files;
pub use text_change::TextChange;
pub use versions::{OpenVersion, Version};
