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

//! A notice.

use chrono::{DateTime, Utc};

/// What a notice is about, by which users choose their mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    /// Someone asks for something that the user decides on.
    Request,
    /// What the user asked for is granted, or is not.
    Decision,
    /// The user is in a project now, or no longer, or owns it.
    Membership,
    /// A project of the user has little time left, or none.
    Time,
    /// The account of the user is about to be erased. It is always mailed.
    Account,
    /// An administrator has something to say.
    Announcement,
}

/// How much a notice matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

/// What a user is told.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub id: String,
    /// `None` for everyone.
    pub user_id: Option<String>,
    pub kind: NoticeKind,
    pub severity: Severity,
    pub title: String,
    pub body: String,
    /// The request it tells of.
    pub request_id: Option<String>,
    /// Whether the user has read it.
    pub is_read: bool,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
}

/// A notice to be.
#[derive(Debug, Clone)]
pub struct NewNotice<'a> {
    pub kind: NoticeKind,
    pub severity: Severity,
    pub title: &'a str,
    pub body: &'a str,
    pub request_id: Option<&'a str>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
}

impl NoticeKind {
    pub const ALL: [Self; 6] = [
        Self::Request,
        Self::Decision,
        Self::Membership,
        Self::Time,
        Self::Account,
        Self::Announcement,
    ];

    /// The word for it in the database.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Request => "request",
            Self::Decision => "decision",
            Self::Membership => "membership",
            Self::Time => "time",
            Self::Account => "account",
            Self::Announcement => "announcement",
        }
    }

    /// The one that a word is for, if there is any.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

impl Severity {
    /// The word for it in the database.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }

    /// The one that a word is for, if there is any.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Info, Self::Warning, Self::Critical]
            .into_iter()
            .find(|severity| severity.name() == name)
    }
}

impl<'a> NewNotice<'a> {
    /// A notice from now on, without an end.
    #[must_use]
    pub fn new(kind: NoticeKind, severity: Severity, title: &'a str, body: &'a str) -> Self {
        Self {
            kind,
            severity,
            title,
            body,
            request_id: None,
            starts_at: Utc::now(),
            ends_at: None,
        }
    }
}
