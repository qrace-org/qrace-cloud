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

use chrono::TimeDelta;
use qrace_cloud::services::accounts::{AccountError, Sessions, Tokens, UserChange};

use crate::utils::accounts::{Accounts, get_identity};

#[tokio::test]
async fn someone_who_comes_back_with_another_email_is_the_same_user_and_has_it_now() {
    let accounts = Accounts::create().await;
    let first = accounts.add_user("Ada@example.com").await;
    accounts
        .projects
        .ensure_personal(&first, 1.0)
        .await
        .unwrap();
    let mut identity = get_identity("university", "ada@example.com");
    identity.email = "Lovelace@example.com".to_owned();

    let again = accounts.users.sign_in(&identity, false).await.unwrap();

    let kept = accounts.users.get(&first.id).await.unwrap();
    let project = accounts.projects.get_personal(&first).await.unwrap();
    assert_eq!(first.email, "ada@example.com");
    assert_eq!((again.id, kept.id), (first.id.clone(), first.id));
    for email in [again.email, kept.email, project.name] {
        assert_eq!(email, "lovelace@example.com");
    }
}

#[tokio::test]
async fn logins_with_different_emails_change_nothing_unless_one_of_them_changes() {
    let accounts = Accounts::create().await;
    accounts.add_user("ada@example.com").await;
    let old = get_identity("university", "ada@example.com");
    let mut other = get_identity("elsewhere", "ada@example.com");
    accounts.users.sign_in(&other, true).await.unwrap();
    other.email = "lovelace@example.com".to_owned();

    let mut emails = Vec::new();
    for identity in [&other, &old, &other, &old] {
        let user = accounts.users.sign_in(identity, false).await.unwrap();
        emails.push(user.email);
    }

    assert_eq!(emails, ["lovelace@example.com"; 4]);
}

#[tokio::test]
async fn nobody_gets_the_email_of_another_user() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    let eve = accounts.add_user("eve@example.com").await;
    let mut identity = get_identity("university", "eve@example.com");
    identity.email = "ada@example.com".to_owned();

    let again = accounts.users.sign_in(&identity, true).await.unwrap();

    let found = accounts
        .users
        .get_by_email("ada@example.com")
        .await
        .unwrap();
    assert_eq!((again.id, again.email), (eve.id, eve.email));
    assert_eq!(found.id, ada.id);

    let mut moved = get_identity("university", "ada@example.com");
    moved.email = "lovelace@example.com".to_owned();
    accounts.users.sign_in(&moved, false).await.unwrap();
    let freed = accounts.users.sign_in(&identity, false).await.unwrap();

    assert_eq!(freed.email, "ada@example.com");
}

#[tokio::test]
async fn an_email_opens_an_account_only_for_a_provider_that_is_trusted_with_it() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    let from_elsewhere = get_identity("elsewhere", "ADA@example.com");

    let refused = accounts.users.sign_in(&from_elsewhere, false).await;
    let linked = accounts.users.sign_in(&from_elsewhere, true).await.unwrap();

    assert!(matches!(refused, Err(AccountError::OtherLogin)));
    assert_eq!(linked.id, ada.id);
}

#[tokio::test]
async fn an_account_that_an_operator_made_is_that_of_whoever_first_shows_its_email() {
    let accounts = Accounts::create().await;
    let made = accounts.users.ensure(" Ada@example.com").await.unwrap();
    let same = accounts.users.ensure("ada@example.com").await.unwrap();

    let first = get_identity("university", "ada@example.com");
    let first = accounts.users.sign_in(&first, false).await.unwrap();
    let second = get_identity("elsewhere", "ada@example.com");
    let second = accounts.users.sign_in(&second, false).await;

    assert_eq!(same.id, made.id);
    assert_eq!(first.id, made.id);
    assert!(matches!(second, Err(AccountError::OtherLogin)));
}

#[tokio::test]
async fn a_user_who_is_shut_out_gets_in_nowhere() {
    let accounts = Accounts::create().await;
    let sessions = Sessions::new(accounts.db.clone(), TimeDelta::hours(1));
    let ada = accounts.add_user("ada@example.com").await;
    accounts.add_user("root@example.com").await;
    accounts
        .users
        .make_admins(&["Root@example.com".to_owned()])
        .await
        .unwrap();
    let secret = sessions.begin(&ada).await.unwrap();

    accounts
        .users
        .change(
            &ada.id,
            &UserChange {
                is_active: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    assert!(sessions.find_user(&secret).await.unwrap().is_none());
    let back = accounts
        .users
        .sign_in(&get_identity("university", "ada@example.com"), false)
        .await;
    assert!(matches!(back, Err(AccountError::Refused(_))));
}

#[tokio::test]
async fn a_user_who_is_let_in_again_has_no_session_or_token_from_before() {
    let accounts = Accounts::create().await;
    let sessions = Sessions::new(accounts.db.clone(), TimeDelta::hours(1));
    let tokens = Tokens::new(accounts.db.clone());
    let ada = accounts.add_user("ada@example.com").await;
    accounts.add_user("root@example.com").await;
    accounts
        .users
        .make_admins(&["root@example.com".to_owned()])
        .await
        .unwrap();
    let session = sessions.begin(&ada).await.unwrap();
    let lifetime = TimeDelta::hours(1);
    let (_, token) = tokens
        .create(&ada, None, None, "laptop", lifetime)
        .await
        .unwrap();

    for is_active in [false, true] {
        let change = UserChange {
            is_active: Some(is_active),
            ..Default::default()
        };
        accounts.users.change(&ada.id, &change).await.unwrap();
    }

    assert!(sessions.find_user(&session).await.unwrap().is_none());
    assert!(tokens.find_owner(&token).await.unwrap().is_none());
}

#[tokio::test]
async fn the_last_administrator_stays_one() {
    let accounts = Accounts::create().await;
    let root = accounts.add_user("root@example.com").await;
    accounts
        .users
        .make_admins(&["root@example.com".to_owned()])
        .await
        .unwrap();

    for change in [
        UserChange {
            is_admin: Some(false),
            ..Default::default()
        },
        UserChange {
            is_active: Some(false),
            ..Default::default()
        },
    ] {
        let refused = accounts.users.change(&root.id, &change).await;
        assert!(
            matches!(refused, Err(AccountError::Conflict(_))),
            "{change:?}"
        );
    }
    assert!(accounts.users.get(&root.id).await.unwrap().is_admin);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_administrators_do_not_leave_at_once() {
    let accounts = Accounts::create().await;
    let emails = ["ada@example.com", "ben@example.com"].map(str::to_owned);
    let ada = accounts.add_user(&emails[0]).await;
    let ben = accounts.add_user(&emails[1]).await;
    let leave = UserChange {
        is_admin: Some(false),
        ..Default::default()
    };

    // Often, as it is a matter of chance whether they meet.
    for _ in 0..20 {
        accounts.users.make_admins(&emails).await.unwrap();
        let (one, other) = tokio::join!(
            accounts.users.change(&ada.id, &leave),
            accounts.users.change(&ben.id, &leave)
        );
        assert!(one.is_ok() != other.is_ok(), "{one:?} {other:?}");
    }
}

#[tokio::test]
async fn a_search_takes_every_letter_as_it_is() {
    let accounts = Accounts::create().await;
    for email in ["a_b@example.com", "acb@example.com"] {
        accounts.add_user(email).await;
    }

    let found = accounts.users.list("A_B", 0, 10).await.unwrap();

    assert_eq!(
        found
            .iter()
            .map(|user| user.email.as_str())
            .collect::<Vec<_>>(),
        ["a_b@example.com"]
    );
    assert_eq!(accounts.users.list("", 1, 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_session_ends_when_it_is_told_to_and_by_itself() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    let sessions = Sessions::new(accounts.db.clone(), TimeDelta::hours(1));
    let secret = sessions.begin(&ada).await.unwrap();
    let short = Sessions::new(accounts.db.clone(), TimeDelta::zero())
        .begin(&ada)
        .await
        .unwrap();

    assert_eq!(
        sessions.find_user(&secret).await.unwrap().unwrap().id,
        ada.id
    );
    assert!(sessions.find_user(&short).await.unwrap().is_none());
    sessions.forget_ended().await.unwrap();
    assert!(sessions.find_user(&secret).await.unwrap().is_some());
    sessions.end(&secret).await.unwrap();
    assert!(sessions.find_user(&secret).await.unwrap().is_none());
}

#[tokio::test]
async fn a_sign_in_that_an_operator_prepares_is_good_once_and_for_a_short_time() {
    let accounts = Accounts::create().await;
    let sessions = Sessions::new(accounts.db.clone(), TimeDelta::hours(1));
    let ada = accounts.add_user("ada@example.com").await;
    let offer = sessions.offer(&ada).await.unwrap();

    let session = sessions.accept(&offer).await.unwrap();
    let again = sessions.accept(&offer).await;
    let late = sessions.offer(&ada).await.unwrap();
    sqlx::query("UPDATE sign_ins SET expires_at = 1")
        .execute(accounts.db.pool())
        .await
        .unwrap();
    let late = sessions.accept(&late).await;
    let closed = sessions.offer(&ada).await.unwrap();
    sqlx::query("UPDATE users SET is_active = 0")
        .execute(accounts.db.pool())
        .await
        .unwrap();
    let closed = sessions.accept(&closed).await;

    assert!(sessions.find_user(&offer).await.unwrap().is_none());
    for refused in [again, late, closed] {
        assert!(matches!(refused, Err(AccountError::OldLogin)));
    }
    assert_ne!(session, offer);
}
