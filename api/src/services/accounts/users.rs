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

//! The people who use a cloud.

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::any::AnyRow;
use sqlx::{Any, Row, Transaction};
use uuid::Uuid;

use crate::libs::db::Db;
use crate::libs::db::time::{from_millis, to_millis};
use crate::services::accounts::error::AccountError;

/// How often the time a user was last active is written down.
const ACTIVITY_STEP: TimeDelta = TimeDelta::hours(1);

/// A person who uses a cloud.
#[derive(Debug, Clone, PartialEq)]
pub struct User {
    pub id: String,
    /// In lower case.
    pub email: String,
    /// Whether they may do everything.
    pub is_admin: bool,
    /// Whether they may do anything.
    pub is_active: bool,
    /// Whether the statistics tell which jobs are theirs, by a name that stands for them.
    pub is_in_statistics: bool,
    pub created_at: DateTime<Utc>,
    pub last_active_at: DateTime<Utc>,
}

/// Who someone is, as a provider says after they signed in with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Identity {
    /// The provider's name in the configuration.
    pub provider: String,
    /// The provider's name for them, which never changes.
    pub subject: String,
    /// An email that the provider has checked to be theirs.
    pub email: String,
}

/// What an administrator changes of a user. What is `None` stays.
#[derive(Debug, Clone, Default)]
pub struct UserChange {
    pub is_admin: Option<bool>,
    pub is_active: Option<bool>,
}

/// The users that a database holds.
#[derive(Debug, Clone)]
pub struct Users {
    db: Db,
}

impl Users {
    /// The users in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// Finds the user who signed in, who is new if neither the provider's name for them nor their email is known.
    ///
    /// Someone known by email only is taken for the same person if `is_linked_by_email`, for a provider that is trusted as
    /// much as the one they came with. An account that nobody has signed in to yet is theirs too.
    ///
    /// If the provider has another email for them than when they last came with it, they get that one, unless it is another
    /// user's.
    ///
    /// # Errors
    ///
    /// Refuses a user who is shut out, and one whose email belongs to a user of another provider.
    pub async fn sign_in(
        &self,
        identity: &Identity,
        is_linked_by_email: bool,
    ) -> Result<User, AccountError> {
        let email = identity.email.trim().to_lowercase();
        let now = Utc::now();
        let mut transaction = self.db.begin().await?;
        let known: Option<(String, String)> = sqlx::query_as(
            "SELECT user_id, email FROM logins WHERE provider = $1 AND subject = $2",
        )
        .bind(&identity.provider)
        .bind(&identity.subject)
        .fetch_optional(&mut *transaction)
        .await?;
        let (id, last_email) = if let Some(known) = known {
            known
        } else {
            let id = ensure_user(&mut transaction, &email, now).await?;
            let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM logins WHERE user_id = $1")
                .bind(&id)
                .fetch_one(&mut *transaction)
                .await?;
            if count > 0 && !is_linked_by_email {
                return Err(AccountError::OtherLogin);
            }
            sqlx::query(
                "INSERT INTO logins (provider, subject, user_id, email) VALUES ($1, $2, $3, $4)",
            )
            .bind(&identity.provider)
            .bind(&identity.subject)
            .bind(&id)
            .bind(&email)
            .execute(&mut *transaction)
            .await?;
            (id, email.clone())
        };
        transaction.commit().await?;
        let user = self.get(&id).await?;
        if !user.is_active {
            return Err(AccountError::Refused(
                "your account is closed: ask an administrator".to_owned(),
            ));
        }
        self.note_activity(&user, now).await?;
        if last_email == email {
            return Ok(user);
        }
        if self.change_email(&user, identity, &email).await? {
            return Ok(User { email, ..user });
        }
        tracing::warn!(
            "the user {} keeps their email, as another user has the one that {} knows them by now",
            user.id,
            identity.provider
        );
        Ok(user)
    }

    /// Gives a user the email that a login of theirs has by now, and their personal project if it is called by the old one.
    /// Says whether nobody else has it. If somebody does, the next sign-in tries it again.
    async fn change_email(
        &self,
        user: &User,
        login: &Identity,
        email: &str,
    ) -> Result<bool, AccountError> {
        let mut transaction = self.db.begin().await?;
        let changed = sqlx::query("UPDATE users SET email = $1 WHERE id = $2")
            .bind(email)
            .bind(&user.id)
            .execute(&mut *transaction)
            .await;
        match changed {
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => return Ok(false),
            changed => changed?,
        };
        sqlx::query(
            "UPDATE projects SET name = $1 WHERE owner_id = $2 AND is_personal = 1 AND name = $3",
        )
        .bind(email)
        .bind(&user.id)
        .bind(&user.email)
        .execute(&mut *transaction)
        .await?;
        sqlx::query("UPDATE logins SET email = $1 WHERE provider = $2 AND subject = $3")
            .bind(email)
            .bind(&login.provider)
            .bind(&login.subject)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(true)
    }

    /// Gets the user with an email, who is new if there is none. Whoever first signs in with it takes a new account over.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn ensure(&self, email: &str) -> Result<User, AccountError> {
        let email = email.trim().to_lowercase();
        let mut transaction = self.db.begin().await?;
        let id = ensure_user(&mut transaction, &email, Utc::now()).await?;
        transaction.commit().await?;
        self.get(&id).await
    }

    /// Gets a user by id.
    ///
    /// # Errors
    ///
    /// Fails if there is none.
    pub async fn get(&self, id: &str) -> Result<User, AccountError> {
        let row = sqlx::query("SELECT * FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await?;
        Ok(read_user(&row.ok_or(AccountError::NotFound("user"))?)?)
    }

    /// Gets a user by email, whatever its case.
    ///
    /// # Errors
    ///
    /// Fails if there is none.
    pub async fn get_by_email(&self, email: &str) -> Result<User, AccountError> {
        let row = sqlx::query("SELECT * FROM users WHERE email = $1")
            .bind(email.trim().to_lowercase())
            .fetch_optional(self.db.pool())
            .await?;
        Ok(read_user(&row.ok_or(AccountError::NotFound("user"))?)?)
    }

    /// Lists the users whose email has a text in it, by email.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list(
        &self,
        search: &str,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<User>, AccountError> {
        let rows = sqlx::query(
            // Not LIKE, to which `_` and `%` in an email mean something else.
            "SELECT * FROM users WHERE $1 = '' OR REPLACE(email, $1, '') <> email ORDER BY email LIMIT $2 OFFSET $3",
        )
        .bind(search.trim().to_lowercase())
        .bind(limit)
        .bind(skip)
        .fetch_all(self.db.pool())
        .await?;
        Ok(rows.iter().map(read_user).collect::<Result<_, _>>()?)
    }

    /// Changes what a user may do. Who is shut out loses every session and token, and signs in anew if let in again.
    ///
    /// # Errors
    ///
    /// Fails if there is no such user, or if no active administrator would be left.
    pub async fn change(&self, id: &str, change: &UserChange) -> Result<User, AccountError> {
        let mut transaction = self.db.begin().await?;
        lock_admins(&mut transaction).await?;
        let changed = sqlx::query(
            "UPDATE users SET is_admin = COALESCE($1, is_admin), is_active = COALESCE($2, is_active) WHERE id = $3",
        )
        .bind(change.is_admin.map(i64::from))
        .bind(change.is_active.map(i64::from))
        .bind(id)
        .execute(&mut *transaction)
        .await?;
        if changed.rows_affected() == 0 {
            return Err(AccountError::NotFound("user"));
        }
        if change.is_active == Some(false) {
            for table in ["sessions", "tokens"] {
                let statement = format!("DELETE FROM {table} WHERE user_id = $1");
                sqlx::query(sqlx::AssertSqlSafe(statement))
                    .bind(id)
                    .execute(&mut *transaction)
                    .await?;
            }
        }
        check_admin_is_left(&mut transaction).await?;
        transaction.commit().await?;
        self.get(id).await
    }

    /// Sets whether the statistics tell which jobs are a user's, by a name that stands for them.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn set_in_statistics(
        &self,
        id: &str,
        is_in_statistics: bool,
    ) -> Result<(), AccountError> {
        sqlx::query("UPDATE users SET is_in_statistics = $1 WHERE id = $2")
            .bind(i64::from(is_in_statistics))
            .bind(id)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// The logins of a user, each with the email that it last gave them.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_logins(&self, id: &str) -> Result<Vec<Identity>, AccountError> {
        let statement = "SELECT provider, subject, email FROM logins WHERE user_id = $1 ORDER BY provider, subject";
        let rows = sqlx::query(statement)
            .bind(id)
            .fetch_all(self.db.pool())
            .await?;
        let read = |row: &sqlx::any::AnyRow| {
            Ok(Identity {
                provider: row.try_get("provider")?,
                subject: row.try_get("subject")?,
                email: row.try_get("email")?,
            })
        };
        Ok(rows.iter().map(read).collect::<Result<_, sqlx::Error>>()?)
    }

    /// Makes administrators of the users with these emails who have signed in. It takes the right from no one.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn make_admins(&self, emails: &[String]) -> Result<(), AccountError> {
        for email in emails {
            sqlx::query("UPDATE users SET is_admin = 1 WHERE email = $1")
                .bind(email.trim().to_lowercase())
                .execute(self.db.pool())
                .await?;
        }
        Ok(())
    }

    /// Writes down that a user is active, unless that was done lately.
    pub(crate) async fn note_activity(
        &self,
        user: &User,
        now: DateTime<Utc>,
    ) -> Result<(), AccountError> {
        if now - user.last_active_at < ACTIVITY_STEP {
            return Ok(());
        }
        sqlx::query("UPDATE users SET last_active_at = $1 WHERE id = $2")
            .bind(to_millis(now))
            .bind(&user.id)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }
}

/// Has another transaction that takes the right from an administrator wait until this one ends.
pub(crate) async fn lock_admins(
    transaction: &mut Transaction<'static, Any>,
) -> Result<(), AccountError> {
    sqlx::query("UPDATE users SET is_admin = 1 WHERE is_admin = 1")
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Refuses what would leave a cloud without an administrator.
pub(crate) async fn check_admin_is_left(
    transaction: &mut Transaction<'static, Any>,
) -> Result<(), AccountError> {
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE is_admin = 1 AND is_active = 1")
            .fetch_one(&mut **transaction)
            .await?;
    if count == 0 {
        return Err(AccountError::Conflict(
            "a cloud needs an administrator, and this is its last".to_owned(),
        ));
    }
    Ok(())
}

/// The id of the user with an email in lower case, who is made if there is none.
async fn ensure_user(
    transaction: &mut Transaction<'static, Any>,
    email: &str,
    now: DateTime<Utc>,
) -> Result<String, AccountError> {
    sqlx::query(
        "INSERT INTO users (id, email, is_admin, is_active, pseudonym, is_in_statistics, created_at, last_active_at) \
         VALUES ($1, $2, 0, 1, $3, 1, $4, $4) ON CONFLICT DO NOTHING",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(email)
    .bind(Uuid::new_v4().to_string())
    .bind(to_millis(now))
    .execute(&mut **transaction)
    .await?;
    let id = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(&mut **transaction)
        .await?;
    Ok(id)
}

/// Reads a user from a row of `users`.
pub(crate) fn read_user(row: &AnyRow) -> Result<User, sqlx::Error> {
    Ok(User {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        is_admin: row.try_get::<i64, _>("is_admin")? != 0,
        is_active: row.try_get::<i64, _>("is_active")? != 0,
        is_in_statistics: row.try_get::<i64, _>("is_in_statistics")? != 0,
        created_at: from_millis(row.try_get("created_at")?),
        last_active_at: from_millis(row.try_get("last_active_at")?),
    })
}
