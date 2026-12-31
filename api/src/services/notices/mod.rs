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

//! What a cloud tells its users: that someone asks them for something, that a project runs out of time, or that a device is
//! down tomorrow. They read it in the cloud's pages, and get it by mail unless they do not want to.

mod mail;
mod notice;
mod store;

pub use mail::{Encryption, MailConfig, MailConfigError, Mailer};
pub use notice::{NewNotice, Notice, NoticeKind, Severity};
pub use store::{NoticeError, Notices};
