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

//! Tokens, which programs show.

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::Row;
use sqlx::any::AnyRow;
use uuid::Uuid;

use crate::libs::crypto::KeyPair;
use crate::libs::db::Db;
use crate::libs::db::time::{from_millis, to_millis};
use crate::services::accounts::error::AccountError;
use crate::services::accounts::keys::make_token_keys;
use crate::services::accounts::project_keys::{Member, admit_token};
use crate::services::accounts::secret::{generate_secret, hash_secret};
use crate::services::accounts::users::{User, Users, read_user};

/// What every token begins with, by which one that was published by mistake is found.
const PREFIX: &str = "qrace_";

/// A token, without the secret that a program shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub id: String,
    pub title: String,
    pub user_id: String,
    /// The project it runs jobs for. Without one it does what its user may do, and its jobs name their project.
    pub project_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Whose a token is, and for what.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenOwner {
    pub token_id: String,
    pub user: User,
    pub project_id: Option<String>,
}

/// The tokens that a database holds.
#[derive(Debug, Clone)]
pub struct Tokens {
    db: Db,
}

impl Tokens {
    /// The tokens in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// Creates a token of a user, for a project they are a member of, and gives the secret, which is not kept. The user's keys, if they
    /// are open, let it open the project if that is encrypted.
    ///
    /// # Errors
    ///
    /// Fails if the user is no member of the project, or cannot open it.
    pub async fn create(
        &self,
        user: &User,
        project_id: Option<&str>,
        pair: Option<&KeyPair>,
        title: &str,
        lifetime: TimeDelta,
    ) -> Result<(Token, String), AccountError> {
        let secret = format!("{PREFIX}{}", generate_secret());
        let now = Utc::now();
        let id = Uuid::new_v4().to_string();
        let keys = project_id.map(|_| make_token_keys(&id, &secret));
        let (token_pair, sealed_key) = keys.unzip();
        let mut transaction = self.db.begin().await?;
        let inserted = sqlx::query(
            // In one statement, so that a member who is taken out meanwhile gets none.
            "INSERT INTO tokens (id, hash, title, user_id, project_id, created_at, expires_at, public_key, sealed_key) \
             SELECT $1, $2, $3, users.id, $5, $6, $7, $8, $9 FROM users WHERE users.id = $4 AND ($5 IS NULL OR EXISTS \
             (SELECT 1 FROM project_members WHERE project_id = $5 AND user_id = $4))",
        )
        .bind(&id)
        .bind(hash_secret(&secret))
        .bind(title)
        .bind(&user.id)
        .bind(project_id)
        .bind(to_millis(now))
        .bind(to_millis(now + lifetime))
        .bind(token_pair.as_ref().map(|pair| pair.public().as_str()))
        .bind(sealed_key)
        .execute(&mut *transaction)
        .await?;
        if inserted.rows_affected() == 0 {
            return Err(AccountError::NotFound("project"));
        }
        if let (Some(project_id), Some(token_pair)) = (project_id, &token_pair) {
            let member = Member {
                project_id,
                user_id: &user.id,
                token_id: None,
                pair,
            };
            admit_token(&mut transaction, member, &id, token_pair).await?;
        }
        transaction.commit().await?;
        Ok((self.get(user, &id).await?, secret))
    }

    /// Finds whose token a secret is of, if it is of one that has not ended, of a user who may get in.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_owner(&self, secret: &str) -> Result<Option<TokenOwner>, AccountError> {
        let now = Utc::now();
        let row = sqlx::query(
            "SELECT users.*, tokens.id AS token_id, tokens.project_id FROM tokens JOIN users ON users.id = tokens.user_id \
             WHERE tokens.hash = $1 AND tokens.expires_at > $2 AND users.is_active = 1",
        )
        .bind(hash_secret(secret))
        .bind(to_millis(now))
        .fetch_optional(self.db.pool())
        .await?;
        let Some(row) = row else { return Ok(None) };
        let user = read_user(&row)?;
        Users::new(self.db.clone())
            .note_activity(&user, now)
            .await?;
        Ok(Some(TokenOwner {
            token_id: row.try_get("token_id")?,
            user,
            project_id: row.try_get("project_id")?,
        }))
    }

    /// Lists the tokens of a user, the newest first.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list(
        &self,
        user: &User,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<Token>, AccountError> {
        let rows =
            sqlx::query("SELECT * FROM tokens WHERE user_id = $1 ORDER BY created_at DESC, id LIMIT $2 OFFSET $3")
                .bind(&user.id)
                .bind(limit)
                .bind(skip)
                .fetch_all(self.db.pool())
                .await?;
        Ok(rows.iter().map(read_token).collect::<Result<_, _>>()?)
    }

    /// Deletes a token of a user.
    ///
    /// # Errors
    ///
    /// Fails if they have none of that id.
    pub async fn delete(&self, user: &User, id: &str) -> Result<(), AccountError> {
        let deleted = sqlx::query("DELETE FROM tokens WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(&user.id)
            .execute(self.db.pool())
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(AccountError::NotFound("token"));
        }
        Ok(())
    }

    /// Gets a token of a user.
    async fn get(&self, user: &User, id: &str) -> Result<Token, AccountError> {
        let row = sqlx::query("SELECT * FROM tokens WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(&user.id)
            .fetch_optional(self.db.pool())
            .await?;
        Ok(read_token(&row.ok_or(AccountError::NotFound("token"))?)?)
    }
}

/// A token from its row.
fn read_token(row: &AnyRow) -> Result<Token, sqlx::Error> {
    Ok(Token {
        id: row.try_get("id")?,
        title: row.try_get("title")?,
        user_id: row.try_get("user_id")?,
        project_id: row.try_get("project_id")?,
        created_at: from_millis(row.try_get("created_at")?),
        expires_at: from_millis(row.try_get("expires_at")?),
    })
}
