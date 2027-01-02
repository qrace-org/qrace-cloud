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

//! The keys that open what is encrypted for a user or for a token.
//!
//! Each user who has a passphrase has a pair of keys. The private one is kept encrypted only: with the passphrase, with a
//! recovery code, and with the secret of each browser in which the passphrase was given. So the database alone opens nothing.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use sqlx::any::AnyRow;
use sqlx::{Any, Row, Transaction};
use tokio::sync::Semaphore;
use zeroize::Zeroizing;

use crate::libs::crypto::{Key, KeyPair, count_letters, generate_salt, stretch};
use crate::libs::db::Db;
use crate::libs::db::time::{from_millis, to_millis};
use crate::services::accounts::error::AccountError;
use crate::services::accounts::project_keys::check_may_drop_keys;
use crate::services::accounts::secret::hash_secret;

/// The fewest letters of a passphrase. Whoever has a copy of the database can try passphrases on it for as long as they like.
const MIN_PASSPHRASE: usize = 15;
/// The most letters of a passphrase.
const MAX_PASSPHRASE: usize = 1000;
/// How many passphrases are tried at once. Each try takes 64 MiB.
const MAX_TRIES: usize = 4;
/// How many letters of a recovery code stand together.
const CODE_GROUP: usize = 4;

/// The keys of the users, and of what acts for them.
#[derive(Debug, Clone)]
pub struct Keys {
    db: Db,
    tries: Arc<Semaphore>,
}

/// What a browser may know of its user's passphrase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassphraseState {
    /// Whether the user has one.
    pub is_set: bool,
    /// Whether it was given in this browser.
    pub is_unlocked: bool,
}

/// The keys of a user, as they are kept.
struct KeptKeys {
    public_key: String,
    salt: String,
    sealed_by_passphrase: String,
    sealed_by_recovery_code: String,
}

impl Keys {
    /// The keys in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self {
            db,
            tries: Arc::new(Semaphore::new(MAX_TRIES)),
        }
    }

    /// Whether a user has a passphrase, and has given it in the browser that shows a secret.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn get_state(
        &self,
        user_id: &str,
        session: &str,
    ) -> Result<PassphraseState, AccountError> {
        let is_set = self.find_set_time(user_id).await?.is_some();
        let is_unlocked = self.open_in_session(session).await?.is_some();
        Ok(PassphraseState {
            is_set,
            is_unlocked,
        })
    }

    /// When a user last chose their passphrase, if they have one.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_set_time(
        &self,
        user_id: &str,
    ) -> Result<Option<DateTime<Utc>>, AccountError> {
        let set_at: Option<i64> =
            sqlx::query_scalar("SELECT set_at FROM user_keys WHERE user_id = $1")
                .bind(user_id)
                .fetch_optional(self.db.pool())
                .await?;
        Ok(set_at.map(from_millis))
    }

    /// Gives a user their first passphrase, and with it their keys. The recovery code that is given is not kept.
    ///
    /// # Errors
    ///
    /// Fails if they have one, or if it is too short.
    pub async fn set_passphrase(
        &self,
        user_id: &str,
        session: &str,
        passphrase: &str,
    ) -> Result<String, AccountError> {
        check_passphrase(passphrase)?;
        let pair = KeyPair::generate();
        let salt = generate_salt();
        let key = self.stretch(passphrase, &salt).await;
        let code = generate_code();
        let mut transaction = self.db.begin().await?;
        let inserted = sqlx::query(
            "INSERT INTO user_keys (user_id, public_key, salt, sealed_by_passphrase, sealed_by_recovery_code, set_at) \
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(pair.public().as_str())
        .bind(&salt)
        .bind(pair.seal_with(&key, &label_user(user_id)))
        .bind(pair.seal_with(&derive_from_code(&code), &label_user(user_id)))
        .bind(to_millis(Utc::now()))
        .execute(&mut *transaction)
        .await?;
        if inserted.rows_affected() == 0 {
            return Err(AccountError::Conflict(
                "you have a passphrase already".to_owned(),
            ));
        }
        unlock_session(&mut transaction, user_id, session, &pair).await?;
        transaction.commit().await?;
        Ok(code)
    }

    /// Takes the passphrase of a user in a browser, which opens what is theirs until it is signed out.
    ///
    /// # Errors
    ///
    /// Fails if they have none, or if it is another.
    pub async fn unlock(
        &self,
        user_id: &str,
        session: &str,
        passphrase: &str,
    ) -> Result<(), AccountError> {
        let kept = self.find(user_id).await?;
        let pair = self.open_by_passphrase(user_id, &kept, passphrase).await?;
        let mut transaction = self.db.begin().await?;
        unlock_session(&mut transaction, user_id, session, &pair).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Gives a user another passphrase. Their keys and their recovery code stay, and their other browsers ask for it.
    ///
    /// # Errors
    ///
    /// Fails if they have none, if `current` is another, or if the new one is too short.
    pub async fn change_passphrase(
        &self,
        user_id: &str,
        session: &str,
        current: &str,
        passphrase: &str,
    ) -> Result<(), AccountError> {
        check_passphrase(passphrase)?;
        let kept = self.find(user_id).await?;
        let pair = self.open_by_passphrase(user_id, &kept, current).await?;
        let sealed = kept.sealed_by_recovery_code.clone();
        self.replace(user_id, session, &kept, &pair, passphrase, &sealed)
            .await
    }

    /// Gives a user who has lost their passphrase another one, for their recovery code. That is used up, and the next one is
    /// given.
    ///
    /// # Errors
    ///
    /// Fails if they have none, if the code is another, or if the new passphrase is too short.
    pub async fn recover(
        &self,
        user_id: &str,
        session: &str,
        code: &str,
        passphrase: &str,
    ) -> Result<String, AccountError> {
        check_passphrase(passphrase)?;
        let kept = self.find(user_id).await?;
        let sealed = &kept.sealed_by_recovery_code;
        let pair = KeyPair::open_with(&derive_from_code(code), sealed, &label_user(user_id))
            .map_err(|_| AccountError::Refused("that is not your recovery code".to_owned()))?;
        kept.check(&pair)?;
        let next = generate_code();
        let sealed = pair.seal_with(&derive_from_code(&next), &label_user(user_id));
        self.replace(user_id, session, &kept, &pair, passphrase, &sealed)
            .await?;
        Ok(next)
    }

    /// Gives a user another recovery code in place of the one they have.
    ///
    /// # Errors
    ///
    /// Fails if they have no passphrase, or if it is another.
    pub async fn renew_recovery_code(
        &self,
        user_id: &str,
        passphrase: &str,
    ) -> Result<String, AccountError> {
        let kept = self.find(user_id).await?;
        let pair = self.open_by_passphrase(user_id, &kept, passphrase).await?;
        let code = generate_code();
        let changed = sqlx::query(
            "UPDATE user_keys SET sealed_by_recovery_code = $1 WHERE user_id = $2 AND sealed_by_recovery_code = $3",
        )
        .bind(pair.seal_with(&derive_from_code(&code), &label_user(user_id)))
        .bind(user_id)
        .bind(&kept.sealed_by_recovery_code)
        .execute(self.db.pool())
        .await?;
        if changed.rows_affected() == 0 {
            return Err(changed_meanwhile());
        }
        Ok(code)
    }

    /// Takes the passphrase from a user, with their keys. What only they could open is lost. They can set another one then.
    ///
    /// # Errors
    ///
    /// Fails if they have none, or if nobody else can open a project that has other members.
    pub async fn delete_passphrase(&self, user_id: &str) -> Result<(), AccountError> {
        let mut transaction = self.db.begin().await?;
        check_may_drop_keys(&mut transaction, user_id).await?;
        let deleted = sqlx::query("DELETE FROM user_keys WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(AccountError::NotFound("passphrase"));
        }
        // Nothing opens these any more, and who has one counts as somebody who can open the project.
        sqlx::query(
            "UPDATE project_members SET sealed_key = NULL, known_key = NULL WHERE user_id = $1",
        )
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        lock_sessions(&mut transaction, user_id).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Opens the keys of a user with the secret of their browser, if their passphrase was given in it.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn open_in_session(&self, session: &str) -> Result<Option<KeyPair>, AccountError> {
        let row = sqlx::query(
            "SELECT sessions.user_id, sealed_key, public_key FROM sessions \
             JOIN user_keys ON user_keys.user_id = sessions.user_id WHERE hash = $1 AND sealed_key IS NOT NULL",
        )
        .bind(hash_secret(session))
        .fetch_optional(self.db.pool())
        .await?;
        let Some(row) = row else { return Ok(None) };
        let label = label_user(row.try_get("user_id")?);
        Ok(open_kept(&row, &derive_from_session(session), &label)?)
    }

    /// Opens the keys of a token with its secret, if it is for a project.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn open_with_token(&self, token: &str) -> Result<Option<KeyPair>, AccountError> {
        let statement = "SELECT id, sealed_key, public_key FROM tokens WHERE hash = $1 AND sealed_key IS NOT NULL";
        let row = sqlx::query(statement)
            .bind(hash_secret(token))
            .fetch_optional(self.db.pool())
            .await?;
        let Some(row) = row else { return Ok(None) };
        let label = label_token(row.try_get("id")?);
        Ok(open_kept(&row, &derive_from_token(token), &label)?)
    }

    /// The keys of a user as they are kept.
    async fn find(&self, user_id: &str) -> Result<KeptKeys, AccountError> {
        let row = sqlx::query("SELECT * FROM user_keys WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(self.db.pool())
            .await?
            .ok_or(AccountError::NotFound("passphrase"))?;
        Ok(KeptKeys {
            public_key: row.try_get("public_key")?,
            salt: row.try_get("salt")?,
            sealed_by_passphrase: row.try_get("sealed_by_passphrase")?,
            sealed_by_recovery_code: row.try_get("sealed_by_recovery_code")?,
        })
    }

    async fn open_by_passphrase(
        &self,
        user_id: &str,
        kept: &KeptKeys,
        passphrase: &str,
    ) -> Result<KeyPair, AccountError> {
        let refusal = || AccountError::Refused("that is not your passphrase".to_owned());
        // Such a long one is nobody's, and would take the cloud's time.
        if count_letters(passphrase) > MAX_PASSPHRASE {
            return Err(refusal());
        }
        let key = self.stretch(passphrase, &kept.salt).await;
        let pair = KeyPair::open_with(&key, &kept.sealed_by_passphrase, &label_user(user_id))
            .map_err(|_| refusal())?;
        kept.check(&pair)?;
        Ok(pair)
    }

    /// Encrypts the keys of a user with another passphrase, unless they have changed since they were read.
    async fn replace(
        &self,
        user_id: &str,
        session: &str,
        kept: &KeptKeys,
        pair: &KeyPair,
        passphrase: &str,
        sealed_by_recovery_code: &str,
    ) -> Result<(), AccountError> {
        let salt = generate_salt();
        let key = self.stretch(passphrase, &salt).await;
        let mut transaction = self.db.begin().await?;
        let changed = sqlx::query(
            "UPDATE user_keys SET salt = $1, sealed_by_passphrase = $2, sealed_by_recovery_code = $3, set_at = $4 \
             WHERE user_id = $5 AND sealed_by_passphrase = $6 AND sealed_by_recovery_code = $7",
        )
        .bind(&salt)
        .bind(pair.seal_with(&key, &label_user(user_id)))
        .bind(sealed_by_recovery_code)
        .bind(to_millis(Utc::now()))
        .bind(user_id)
        .bind(&kept.sealed_by_passphrase)
        .bind(&kept.sealed_by_recovery_code)
        .execute(&mut *transaction)
        .await?;
        if changed.rows_affected() == 0 {
            return Err(changed_meanwhile());
        }
        lock_sessions(&mut transaction, user_id).await?;
        unlock_session(&mut transaction, user_id, session, pair).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// The key of a passphrase, made on a thread that nobody else waits for.
    async fn stretch(&self, passphrase: &str, salt: &str) -> Key {
        let place = Arc::clone(&self.tries)
            .acquire_owned()
            .await
            .expect("the semaphore is never closed");
        let passphrase = Zeroizing::new(passphrase.to_owned());
        let salt = salt.to_owned();
        tokio::task::spawn_blocking(move || {
            // It goes on if nobody waits for it any more, and so does what it takes.
            let _place = place;
            stretch(&passphrase, &salt)
        })
        .await
        .expect("a passphrase is stretched without a fault")
    }
}

impl KeptKeys {
    /// Refuses a pair whose public key is not the one that others encrypt with.
    fn check(&self, pair: &KeyPair) -> Result<(), AccountError> {
        if pair.public().as_str() == self.public_key {
            return Ok(());
        }
        Err(AccountError::Conflict(
            "somebody has changed your public key in the database: tell who runs this cloud"
                .to_owned(),
        ))
    }
}

/// Makes the pair of a new token, and gives it with the private key as it is kept.
pub(crate) fn make_token_keys(id: &str, secret: &str) -> (KeyPair, String) {
    let pair = KeyPair::generate();
    let sealed = pair.seal_with(&derive_from_token(secret), &label_token(id));
    (pair, sealed)
}

/// Refuses a passphrase that is easily guessed, or that is no passphrase.
fn check_passphrase(passphrase: &str) -> Result<(), AccountError> {
    let length = count_letters(passphrase);
    if !(MIN_PASSPHRASE..=MAX_PASSPHRASE).contains(&length) {
        return Err(AccountError::Invalid(format!(
            "a passphrase has from {MIN_PASSPHRASE} to {MAX_PASSPHRASE} characters"
        )));
    }
    Ok(())
}

/// Keeps the keys of a user in the session of their browser, encrypted with its secret.
async fn unlock_session(
    transaction: &mut Transaction<'static, Any>,
    user_id: &str,
    session: &str,
    pair: &KeyPair,
) -> Result<(), AccountError> {
    sqlx::query("UPDATE sessions SET sealed_key = $1 WHERE hash = $2 AND user_id = $3")
        .bind(pair.seal_with(&derive_from_session(session), &label_user(user_id)))
        .bind(hash_secret(session))
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Has all browsers of a user ask for the passphrase again.
async fn lock_sessions(
    transaction: &mut Transaction<'static, Any>,
    user_id: &str,
) -> Result<(), AccountError> {
    sqlx::query("UPDATE sessions SET sealed_key = NULL WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Opens the pair of a row, if it is still the one whose public key is there.
fn open_kept(row: &AnyRow, key: &Key, label: &str) -> Result<Option<KeyPair>, sqlx::Error> {
    let sealed: String = row.try_get("sealed_key")?;
    let public: String = row.try_get("public_key")?;
    let pair = KeyPair::open_with(key, &sealed, label).ok();
    Ok(pair.filter(|pair| pair.public().as_str() == public))
}

/// Makes a code of 128 random bits, in groups that are easily copied.
fn generate_code() -> String {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).expect("the system has random numbers");
    let groups = bytes.chunks(CODE_GROUP / 2).map(|group| {
        let digits = group.iter().map(|byte| format!("{byte:02x}"));
        digits.collect::<String>()
    });
    groups.collect::<Vec<_>>().join("-")
}

/// The key that a recovery code gives, however somebody has typed it.
fn derive_from_code(code: &str) -> Key {
    let digits = code.chars().filter(char::is_ascii_alphanumeric);
    let digits = Zeroizing::new(digits.collect::<String>().to_ascii_lowercase());
    Key::derive(
        digits.as_bytes(),
        "the keys of a user, by their recovery code",
    )
}

/// The key that the secret of a browser gives. The database has the hash of that secret, which is another.
fn derive_from_session(secret: &str) -> Key {
    Key::derive(secret.as_bytes(), "the keys of a user, by their session")
}

/// The key that the secret of a token gives.
fn derive_from_token(secret: &str) -> Key {
    Key::derive(secret.as_bytes(), "the keys of a token, by its secret")
}

fn label_user(id: &str) -> String {
    format!("the private key of user {id}")
}

fn label_token(id: &str) -> String {
    format!("the private key of token {id}")
}

fn changed_meanwhile() -> AccountError {
    AccountError::Conflict("your passphrase was changed meanwhile: try again".to_owned())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn a_passphrase_that_nobody_waits_for_any_more_takes_its_place_until_it_is_tried() {
        let folder = tempfile::tempdir().unwrap();
        let url = format!("sqlite://{}/cloud.db", folder.path().display());
        let keys = Keys::new(Db::connect(&url).await.unwrap());
        let salt = generate_salt();

        let dropped = keys.stretch("correct horse battery", &salt);
        let ended = tokio::time::timeout(Duration::from_millis(1), dropped).await;

        assert!(ended.is_err());
        assert_eq!(keys.tries.available_permits(), MAX_TRIES - 1);
        let all = u32::try_from(MAX_TRIES).unwrap();
        drop(keys.tries.acquire_many(all).await.unwrap());
    }
}
