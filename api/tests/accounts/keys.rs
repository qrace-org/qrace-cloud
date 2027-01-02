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

use chrono::TimeDelta;
use qrace_cloud::services::accounts::{
    AccountError, Keys, PassphraseState, Sessions, Tokens, User,
};
use sqlx::Row;

use crate::utils::accounts::Accounts;

const PASSPHRASE: &str = "correct horse battery";
const OTHER: &str = "staple battery horse";
const HOUR: TimeDelta = TimeDelta::hours(1);
const LOCKED: PassphraseState = PassphraseState {
    is_set: true,
    is_unlocked: false,
};
const UNLOCKED: PassphraseState = PassphraseState {
    is_set: true,
    is_unlocked: true,
};

/// A user who has set a passphrase in a browser.
struct Owner {
    accounts: Accounts,
    keys: Keys,
    user: User,
    session: String,
    recovery_code: String,
    public_key: String,
}

impl Owner {
    async fn create() -> Self {
        let accounts = Accounts::create().await;
        let keys = Keys::new(accounts.db.clone());
        let user = accounts.add_user("ada@example.com").await;
        let session = begin_session(&accounts, &user).await;
        let recovery_code = keys
            .set_passphrase(&user.id, &session, PASSPHRASE)
            .await
            .unwrap();
        let pair = keys.open_in_session(&session).await.unwrap().unwrap();
        Self {
            accounts,
            keys,
            user,
            session,
            recovery_code,
            public_key: pair.public().as_str().to_owned(),
        }
    }

    /// The public key that a browser opens, if it opens any.
    async fn open(&self, session: &str) -> Option<String> {
        let pair = self.keys.open_in_session(session).await.unwrap()?;
        Some(pair.public().as_str().to_owned())
    }

    async fn unlock(&self, session: &str, passphrase: &str) -> Result<(), AccountError> {
        self.keys.unlock(&self.user.id, session, passphrase).await
    }
}

async fn begin_session(accounts: &Accounts, user: &User) -> String {
    let sessions = Sessions::new(accounts.db.clone(), HOUR);
    sessions.begin(user).await.unwrap()
}

#[tokio::test]
async fn a_lost_passphrase_is_replaced_with_the_recovery_code() {
    let owner = Owner::create().await;
    let (keys, id) = (&owner.keys, &owner.user.id);
    let key = owner.open(&owner.session).await;
    let later = begin_session(&owner.accounts, &owner.user).await;
    let typed = owner.recovery_code.to_uppercase().replace('-', " ");

    let next = keys.recover(id, &later, &typed, OTHER).await.unwrap();

    assert!(key.is_some());
    assert_eq!(owner.open(&later).await, key);
    // The browser from before asks for the new one.
    assert_eq!(keys.get_state(id, &owner.session).await.unwrap(), LOCKED);
    let old = owner.unlock(&owner.session, PASSPHRASE).await;
    assert!(matches!(old, Err(AccountError::Refused(_))), "{old:?}");
    owner.unlock(&owner.session, OTHER).await.unwrap();
    assert_eq!(owner.open(&owner.session).await, key);
    let used = keys.recover(id, &later, &owner.recovery_code, OTHER).await;
    assert!(matches!(used, Err(AccountError::Refused(_))), "{used:?}");
    keys.recover(id, &later, &next, PASSPHRASE).await.unwrap();
}

#[tokio::test]
async fn a_passphrase_is_changed_by_who_knows_it_and_the_recovery_code_stays() {
    let owner = Owner::create().await;
    let (keys, id, session) = (&owner.keys, &owner.user.id, &owner.session);
    let key = owner.open(session).await;

    let refused = keys.change_passphrase(id, session, OTHER, OTHER).await;
    let changed = keys.change_passphrase(id, session, PASSPHRASE, OTHER).await;

    assert!(matches!(refused, Err(AccountError::Refused(_))));
    changed.unwrap();
    assert_eq!(owner.open(session).await, key);
    let code = &owner.recovery_code;
    keys.recover(id, session, code, PASSPHRASE).await.unwrap();
    assert_eq!(owner.open(session).await, key);
}

#[tokio::test]
async fn another_recovery_code_takes_the_place_of_the_one_before() {
    let owner = Owner::create().await;
    let (keys, id, session) = (&owner.keys, &owner.user.id, &owner.session);

    let refused = keys.renew_recovery_code(id, OTHER).await;
    let next = keys.renew_recovery_code(id, PASSPHRASE).await.unwrap();

    assert!(matches!(refused, Err(AccountError::Refused(_))));
    let code = &owner.recovery_code;
    let old = keys.recover(id, session, code, OTHER).await;
    assert!(matches!(old, Err(AccountError::Refused(_))));
    keys.recover(id, session, &next, OTHER).await.unwrap();
}

#[tokio::test]
async fn a_browser_opens_the_keys_once_it_has_the_passphrase_and_until_it_is_signed_out() {
    let owner = Owner::create().await;
    let keys = &owner.keys;
    let later = begin_session(&owner.accounts, &owner.user).await;

    let before = keys.get_state(&owner.user.id, &later).await.unwrap();
    let wrong = owner.unlock(&later, OTHER).await;
    owner.unlock(&later, PASSPHRASE).await.unwrap();
    let after = keys.get_state(&owner.user.id, &later).await.unwrap();

    assert_eq!((before, after), (LOCKED, UNLOCKED));
    assert!(matches!(wrong, Err(AccountError::Refused(_))));
    let sessions = Sessions::new(owner.accounts.db.clone(), HOUR);
    sessions.end(&later).await.unwrap();
    assert_eq!(owner.open(&later).await, None);
}

#[tokio::test]
async fn who_has_lost_everything_begins_with_other_keys() {
    let owner = Owner::create().await;
    let (keys, id, session) = (&owner.keys, &owner.user.id, &owner.session);
    let key = owner.open(session).await;

    let second = keys.set_passphrase(id, session, OTHER).await;
    keys.delete_passphrase(id).await.unwrap();
    let locked = owner.open(session).await;
    keys.set_passphrase(id, session, OTHER).await.unwrap();

    assert!(matches!(second, Err(AccountError::Conflict(_))));
    assert_eq!(locked, None);
    let other = owner.open(session).await;
    assert!(other.is_some() && other != key);
}

#[tokio::test]
async fn a_passphrase_is_as_long_as_it_looks() {
    let owner = Owner::create().await;
    let (keys, id, session) = (&owner.keys, &owner.user.id, &owner.session);

    // Eight letters, each with its accent beside it, and one that stands for eighteen.
    for short in ["e\u{301}".repeat(8), "\u{fdfa}".to_owned()] {
        let changed = keys
            .change_passphrase(id, session, PASSPHRASE, &short)
            .await;
        assert!(matches!(changed, Err(AccountError::Invalid(_))), "{short}");
    }
}

#[tokio::test]
async fn a_short_passphrase_is_refused() {
    let owner = Owner::create().await;
    let (keys, id, session) = (&owner.keys, &owner.user.id, &owner.session);

    let changed = keys
        .change_passphrase(id, session, PASSPHRASE, "fourteen chars")
        .await;
    let code = &owner.recovery_code;
    let recovered = keys.recover(id, session, code, "fourteen chars").await;
    keys.delete_passphrase(id).await.unwrap();
    let set = keys.set_passphrase(id, session, "fourteen chars").await;

    for refused in [changed.err(), recovered.err(), set.err()] {
        assert!(matches!(refused, Some(AccountError::Invalid(_))));
    }
}

#[tokio::test]
async fn keys_that_somebody_puts_in_place_of_a_users_are_not_opened() {
    let owner = Owner::create().await;
    let eve = owner.accounts.add_user("eve@example.com").await;
    let of_eve = begin_session(&owner.accounts, &eve).await;
    let set = owner.keys.set_passphrase(&eve.id, &of_eve, OTHER).await;
    set.unwrap();

    for (table, column) in [("user_keys", "public_key"), ("sessions", "sealed_key")] {
        owner.unlock(&owner.session, PASSPHRASE).await.unwrap();
        assert!(owner.open(&owner.session).await.is_some());
        let of = |id: &str| format!("SELECT {column} FROM {table} WHERE user_id = '{id}'");
        let put = format!(
            "UPDATE {table} SET {column} = ({}) WHERE user_id = '{}'",
            of(&eve.id),
            owner.user.id
        );
        sqlx::query(sqlx::AssertSqlSafe(put))
            .execute(owner.accounts.db.pool())
            .await
            .unwrap();

        assert_eq!(owner.open(&owner.session).await, None, "{table}");
        // As it was, for the next one.
        let own = "UPDATE user_keys SET public_key = $1 WHERE user_id = $2";
        sqlx::query(own)
            .bind(&owner.public_key)
            .bind(&owner.user.id)
            .execute(owner.accounts.db.pool())
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn keys_that_do_not_belong_together_are_neither_unlocked_nor_changed() {
    let owner = Owner::create().await;
    let (keys, id, session) = (&owner.keys, &owner.user.id, &owner.session);
    sqlx::query("UPDATE user_keys SET public_key = 'another'")
        .execute(owner.accounts.db.pool())
        .await
        .unwrap();

    let unlocked = owner.unlock(session, PASSPHRASE).await;
    let changed = keys.change_passphrase(id, session, PASSPHRASE, OTHER).await;
    let code = &owner.recovery_code;
    let recovered = keys.recover(id, session, code, OTHER).await;

    for refused in [unlocked.err(), changed.err(), recovered.err()] {
        assert!(matches!(refused, Some(AccountError::Conflict(_))));
    }
}

#[tokio::test]
async fn a_token_for_a_project_has_keys_that_its_secret_opens() {
    let accounts = Accounts::create().await;
    let (keys, tokens) = (
        Keys::new(accounts.db.clone()),
        Tokens::new(accounts.db.clone()),
    );
    let ada = accounts.add_user("ada@example.com").await;
    let project = accounts.add_project("Notes", &ada).await;
    let (_, of_project) = tokens
        .create(&ada, Some(&project.id), None, "laptop", HOUR)
        .await
        .unwrap();
    let (_, of_none) = tokens
        .create(&ada, None, None, "script", HOUR)
        .await
        .unwrap();

    assert!(keys.open_with_token(&of_project).await.unwrap().is_some());
    assert!(keys.open_with_token(&of_none).await.unwrap().is_none());
    assert!(keys.open_with_token("qrace_other").await.unwrap().is_none());
}

#[tokio::test]
async fn the_database_has_nothing_that_opens_the_keys() {
    let owner = Owner::create().await;
    let rows = sqlx::query(
        "SELECT hash, sealed_key, public_key, salt, sealed_by_passphrase, sealed_by_recovery_code \
         FROM sessions JOIN user_keys ON user_keys.user_id = sessions.user_id",
    )
    .fetch_all(owner.accounts.db.pool())
    .await
    .unwrap();

    let kept: Vec<String> = (0..6).map(|column| rows[0].get(column)).collect();

    for secret in [PASSPHRASE, &owner.session, &owner.recovery_code] {
        assert!(kept.iter().all(|text| !text.contains(secret)), "{kept:?}");
    }
    // The hash of a session's secret, which the database has, is not what encrypts.
    assert_eq!(owner.open(&kept[0]).await, None);
}
