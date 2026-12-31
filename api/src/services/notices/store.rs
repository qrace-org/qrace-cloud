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

//! The notices of a database, which holds their mail too until it is sent.

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::Row;
use sqlx::any::AnyRow;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::libs::db::time::{from_millis, to_millis};
use crate::libs::db::{Db, DbError};
use crate::services::notices::notice::{NewNotice, Notice, NoticeKind, Severity};

/// How many times a mail is tried, after 1, 4, 9 and 16 minutes.
const MAX_ATTEMPTS: i64 = 5;
/// A mail that is older is not sent any more, such as when a cloud had no mail server until today.
const MAX_MAIL_AGE: TimeDelta = TimeDelta::days(2);
/// How many notices may wait for one who watches.
const MAX_UNSEEN: usize = 256;
/// What the user `$1` sees at the time `$2`: what is for them or for everyone, and not for later or over.
const IS_SHOWN: &str = "(notices.user_id = $1 OR notices.user_id IS NULL) AND starts_at <= $2 AND (ends_at IS NULL OR ends_at > $2)";
const IS_READ: &str =
    "EXISTS (SELECT 1 FROM notice_reads WHERE notice_id = notices.id AND user_id = $1)";

/// Why something about a notice is not done.
#[derive(Debug, thiserror::Error)]
pub enum NoticeError {
    #[error("there is no such notice")]
    NotFound,
    #[error(transparent)]
    Database(#[from] DbError),
}

/// The notices that a database holds.
#[derive(Debug, Clone)]
pub struct Notices {
    db: Db,
    news: broadcast::Sender<Option<String>>,
}

/// A mail that is to be sent.
#[derive(Debug)]
pub(crate) struct Mail {
    pub(crate) notice_id: String,
    pub(crate) email: String,
    pub(crate) title: String,
    pub(crate) body: String,
}

impl From<sqlx::Error> for NoticeError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.into())
    }
}

impl Notices {
    /// The notices in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self {
            db,
            news: broadcast::Sender::new(MAX_UNSEEN),
        }
    }

    /// Whose notices change, from now on: those of a user, or of everyone for `None`.
    #[must_use]
    pub fn watch(&self) -> broadcast::Receiver<Option<String>> {
        self.news.subscribe()
    }

    /// Tells a user something, and mails it unless they want no mail of its kind.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn tell(&self, user_id: &str, new: &NewNotice<'_>) -> Result<Notice, NoticeError> {
        let id = self.insert(Some(user_id), new).await?;
        self.get(&id).await
    }

    /// Tells everyone something, in the cloud's pages only.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn announce(&self, new: &NewNotice<'_>) -> Result<Notice, NoticeError> {
        let id = self.insert(None, new).await?;
        self.get(&id).await
    }

    /// Lists what a user is told, the newest first.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list(
        &self,
        user_id: &str,
        is_unread_only: bool,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<Notice>, NoticeError> {
        let statement = format!(
            "SELECT notices.*, CASE WHEN {IS_READ} THEN 1 ELSE 0 END AS is_read FROM notices \
             WHERE {IS_SHOWN} AND ($3 = 0 OR NOT {IS_READ}) ORDER BY starts_at DESC, id LIMIT $4 OFFSET $5"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(user_id)
            .bind(to_millis(Utc::now()))
            .bind(i64::from(is_unread_only))
            .bind(limit)
            .bind(skip)
            .fetch_all(self.db.pool())
            .await?;
        Ok(rows.iter().map(read_notice).collect::<Result<_, _>>()?)
    }

    /// Lists what administrators have announced, to whomever, those that start last first. None of it counts as read.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_announced(&self, skip: i64, limit: i64) -> Result<Vec<Notice>, NoticeError> {
        let rows = sqlx::query(
            "SELECT notices.*, 0 AS is_read FROM notices WHERE kind = 'announcement' \
             ORDER BY starts_at DESC, id LIMIT $1 OFFSET $2",
        )
        .bind(limit)
        .bind(skip)
        .fetch_all(self.db.pool())
        .await?;
        Ok(rows.iter().map(read_notice).collect::<Result<_, _>>()?)
    }

    /// Notes that a user has read a notice, or all that they are shown for `None`.
    ///
    /// # Errors
    ///
    /// Fails if they are shown no such notice.
    pub async fn note_read(&self, user_id: &str, id: Option<&str>) -> Result<(), NoticeError> {
        let is_known = format!("SELECT COUNT(*) FROM notices WHERE {IS_SHOWN} AND id = $3");
        if let Some(id) = id {
            let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(is_known))
                .bind(user_id)
                .bind(to_millis(Utc::now()))
                .bind(id)
                .fetch_one(self.db.pool())
                .await?;
            if count == 0 {
                return Err(NoticeError::NotFound);
            }
        }
        let statement = format!(
            "INSERT INTO notice_reads (notice_id, user_id) SELECT notices.id, users.id FROM notices, users \
             WHERE users.id = $1 AND {IS_SHOWN} AND ($3 = '' OR notices.id = $3) ON CONFLICT DO NOTHING"
        );
        let noted = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(user_id)
            .bind(to_millis(Utc::now()))
            .bind(id.unwrap_or_default())
            .execute(self.db.pool())
            .await?;
        if noted.rows_affected() > 0 {
            self.tell_of(Some(user_id));
        }
        Ok(())
    }

    /// Takes an announcement back.
    ///
    /// # Errors
    ///
    /// Fails if there is none.
    pub async fn delete_announcement(&self, id: &str) -> Result<(), NoticeError> {
        let deleted = sqlx::query("DELETE FROM notices WHERE id = $1 AND kind = 'announcement'")
            .bind(id)
            .execute(self.db.pool())
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(NoticeError::NotFound);
        }
        self.tell_of(None);
        Ok(())
    }

    /// Takes back what those who decide on a request were told, once it is decided.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn delete_of_request(&self, request_id: &str) -> Result<(), NoticeError> {
        let told: Vec<Option<String>> = sqlx::query_scalar(
            "DELETE FROM notices WHERE request_id = $1 AND kind = 'request' RETURNING user_id",
        )
        .bind(request_id)
        .fetch_all(self.db.pool())
        .await?;
        for user_id in told {
            self.tell_of(user_id.as_deref());
        }
        Ok(())
    }

    /// Tells those who watch of the announcements that started or ended after a time, until another.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn tell_of_announcements(
        &self,
        after: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<(), NoticeError> {
        let user_ids: Vec<Option<String>> = sqlx::query_scalar(
            "SELECT DISTINCT user_id FROM notices WHERE kind = 'announcement' \
             AND ((starts_at > $1 AND starts_at <= $2) OR (ends_at > $1 AND ends_at <= $2))",
        )
        .bind(to_millis(after))
        .bind(to_millis(until))
        .fetch_all(self.db.pool())
        .await?;
        for user_id in user_ids {
            self.tell_of(user_id.as_deref());
        }
        Ok(())
    }

    /// Deletes the notices that began before a time.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn delete_old(&self, before: DateTime<Utc>) -> Result<(), NoticeError> {
        sqlx::query("DELETE FROM notices WHERE starts_at < $1")
            .bind(to_millis(before))
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// The last notice of a kind that a user got since a time, and whether it went by mail too.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_last(
        &self,
        user_id: &str,
        kind: NoticeKind,
        since: DateTime<Utc>,
    ) -> Result<Option<(Notice, bool)>, NoticeError> {
        let row = sqlx::query(
            "SELECT notices.*, 0 AS is_read FROM notices WHERE user_id = $1 AND kind = $2 AND starts_at > $3 \
             ORDER BY starts_at DESC, id LIMIT 1",
        )
        .bind(user_id)
        .bind(kind.name())
        .bind(to_millis(since))
        .fetch_optional(self.db.pool())
        .await?;
        let read = |row: &AnyRow| -> Result<(Notice, bool), sqlx::Error> {
            let mail: String = row.try_get("mail")?;
            Ok((read_notice(row)?, mail == "sent"))
        };
        Ok(row.as_ref().map(read).transpose()?)
    }

    /// How many notices of a kind a user got since a time.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn count(
        &self,
        user_id: &str,
        kind: NoticeKind,
        since: DateTime<Utc>,
    ) -> Result<i64, NoticeError> {
        Ok(sqlx::query_scalar(
            "SELECT COUNT(*) FROM notices WHERE user_id = $1 AND kind = $2 AND starts_at >= $3",
        )
        .bind(user_id)
        .bind(kind.name())
        .bind(to_millis(since))
        .fetch_one(self.db.pool())
        .await?)
    }

    /// The kinds of notices that a user wants no mail of.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn get_mail_refusals(&self, user_id: &str) -> Result<Vec<NoticeKind>, NoticeError> {
        let names: Vec<String> =
            sqlx::query_scalar("SELECT kind FROM mail_refusals WHERE user_id = $1 ORDER BY kind")
                .bind(user_id)
                .fetch_all(self.db.pool())
                .await?;
        Ok(names
            .iter()
            .filter_map(|name| NoticeKind::from_name(name))
            .collect())
    }

    /// Sets the kinds of notices that a user wants no mail of.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn set_mail_refusals(
        &self,
        user_id: &str,
        kinds: &[NoticeKind],
    ) -> Result<(), NoticeError> {
        let mut transaction = self.db.begin().await?;
        sqlx::query("DELETE FROM mail_refusals WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        for kind in kinds {
            sqlx::query(
                "INSERT INTO mail_refusals (user_id, kind) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(user_id)
            .bind(kind.name())
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Finds the next mail that is due. A user who is shut out gets none.
    pub(crate) async fn find_mail(&self) -> Result<Option<Mail>, NoticeError> {
        let now = Utc::now();
        let row = sqlx::query(
            "SELECT notices.id, email, title, body FROM notices JOIN users ON users.id = notices.user_id \
             WHERE mail = 'waiting' AND mail_due_at <= $1 AND starts_at > $2 AND is_active = 1 \
             ORDER BY mail_due_at, notices.id LIMIT 1",
        )
        .bind(to_millis(now))
        .bind(to_millis(now - MAX_MAIL_AGE))
        .fetch_optional(self.db.pool())
        .await?;
        let read = |row: AnyRow| -> Result<Mail, sqlx::Error> {
            Ok(Mail {
                notice_id: row.try_get("id")?,
                email: row.try_get("email")?,
                title: row.try_get("title")?,
                body: row.try_get("body")?,
            })
        };
        Ok(row.map(read).transpose()?)
    }

    /// Notes that a mail is about to be tried, and puts it off, so that one which cannot be sent does not hold up the rest.
    pub(crate) async fn note_attempt(&self, notice_id: &str) -> Result<(), NoticeError> {
        let minute = TimeDelta::minutes(1).num_milliseconds();
        sqlx::query(
            "UPDATE notices SET mail_attempts = mail_attempts + 1, \
             mail_due_at = $1 + (mail_attempts + 1) * (mail_attempts + 1) * $2 WHERE id = $3",
        )
        .bind(to_millis(Utc::now()))
        .bind(minute)
        .bind(notice_id)
        .execute(self.db.pool())
        .await?;
        Ok(())
    }

    /// Notes that a mail is sent.
    pub(crate) async fn note_sent(&self, notice_id: &str) -> Result<(), NoticeError> {
        sqlx::query("UPDATE notices SET mail = 'sent' WHERE id = $1")
            .bind(notice_id)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// Gives a mail up that was tried often enough, or at once if it can never be sent.
    pub(crate) async fn note_failed(
        &self,
        notice_id: &str,
        is_for_good: bool,
    ) -> Result<(), NoticeError> {
        sqlx::query(
            "UPDATE notices SET mail = 'failed' WHERE id = $1 AND ($2 = 1 OR mail_attempts >= $3)",
        )
        .bind(notice_id)
        .bind(i64::from(is_for_good))
        .bind(MAX_ATTEMPTS)
        .execute(self.db.pool())
        .await?;
        Ok(())
    }

    /// Gets a notice.
    async fn get(&self, id: &str) -> Result<Notice, NoticeError> {
        let row = sqlx::query("SELECT notices.*, 0 AS is_read FROM notices WHERE id = $1")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await?;
        Ok(read_notice(&row.ok_or(NoticeError::NotFound)?)?)
    }

    /// Keeps a notice.
    async fn insert(
        &self,
        user_id: Option<&str>,
        new: &NewNotice<'_>,
    ) -> Result<String, NoticeError> {
        let mail = match user_id {
            Some(user_id) if self.wants_mail(user_id, new.kind).await? => "waiting",
            _ => "none",
        };
        let id = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO notices (id, user_id, kind, severity, title, body, request_id, starts_at, ends_at, mail, \
             mail_attempts, mail_due_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 0, $8)",
        )
        .bind(&id)
        .bind(user_id)
        .bind(new.kind.name())
        .bind(new.severity.name())
        .bind(new.title)
        .bind(new.body)
        .bind(new.request_id)
        .bind(to_millis(new.starts_at))
        .bind(new.ends_at.map(to_millis))
        .bind(mail)
        .execute(self.db.pool())
        .await?;
        self.tell_of(user_id);
        Ok(id)
    }

    /// Tells those who watch that the notices of a user have changed, or those of everyone for `None`.
    fn tell_of(&self, user_id: Option<&str>) {
        // It fails if nobody watches.
        let _ = self.news.send(user_id.map(str::to_owned));
    }

    /// Whether a user gets notices of a kind by mail.
    async fn wants_mail(&self, user_id: &str, kind: NoticeKind) -> Result<bool, NoticeError> {
        Ok(kind == NoticeKind::Account || !self.get_mail_refusals(user_id).await?.contains(&kind))
    }
}

/// A notice from its row.
fn read_notice(row: &AnyRow) -> Result<Notice, sqlx::Error> {
    let kind: String = row.try_get("kind")?;
    let severity: String = row.try_get("severity")?;
    let ends_at: Option<i64> = row.try_get("ends_at")?;
    Ok(Notice {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        kind: NoticeKind::from_name(&kind).ok_or_else(|| spoiled("kind"))?,
        severity: Severity::from_name(&severity).ok_or_else(|| spoiled("severity"))?,
        title: row.try_get("title")?,
        body: row.try_get("body")?,
        request_id: row.try_get("request_id")?,
        is_read: row.try_get::<i64, _>("is_read")? != 0,
        starts_at: from_millis(row.try_get("starts_at")?),
        ends_at: ends_at.map(from_millis),
    })
}

/// The error of a column with something that this program did not write.
fn spoiled(column: &str) -> sqlx::Error {
    sqlx::Error::ColumnDecode {
        index: column.to_owned(),
        source: "it is nothing that a cloud writes".into(),
    }
}
