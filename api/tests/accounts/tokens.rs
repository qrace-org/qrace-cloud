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
use qrace_cloud::services::accounts::{AccountError, Tokens};

use crate::utils::accounts::Accounts;

const HOUR: TimeDelta = TimeDelta::hours(1);

#[tokio::test]
async fn a_token_opens_its_own_project_and_is_shown_once() {
    let accounts = Accounts::create().await;
    let tokens = Tokens::new(accounts.db.clone());
    let ada = accounts.add_user("ada@example.com").await;
    let project = accounts.add_project("Notes", &ada).await;

    let (token, secret) = tokens
        .create(&ada, Some(&project.id), None, "laptop", HOUR)
        .await
        .unwrap();
    let owner = tokens.find_owner(&secret).await.unwrap().unwrap();

    assert!(secret.starts_with("qrace_"));
    assert_eq!(
        (owner.user.id, owner.project_id),
        (ada.id.clone(), Some(project.id))
    );
    assert_eq!(
        tokens.list(&ada, 0, 10).await.unwrap(),
        std::slice::from_ref(&token)
    );
    assert!(!format!("{token:?}").contains(&secret));
    assert!(
        tokens
            .find_owner(&secret[..secret.len() - 1])
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn nobody_gets_a_token_for_a_project_of_others() {
    let accounts = Accounts::create().await;
    let tokens = Tokens::new(accounts.db.clone());
    let ada = accounts.add_user("ada@example.com").await;
    let eve = accounts.add_user("eve@example.com").await;
    let project = accounts.add_project("Notes", &ada).await;

    let refused = tokens
        .create(&eve, Some(&project.id), None, "laptop", HOUR)
        .await;

    assert!(matches!(refused, Err(AccountError::NotFound("project"))));
    assert!(
        tokens
            .create(&eve, None, None, "laptop", HOUR)
            .await
            .unwrap()
            .0
            .project_id
            .is_none()
    );
}

#[tokio::test]
async fn a_token_ends_with_its_time_its_membership_and_its_project() {
    let accounts = Accounts::create().await;
    let tokens = Tokens::new(accounts.db.clone());
    let ada = accounts.add_user("ada@example.com").await;
    let ben = accounts.add_user("ben@example.com").await;
    let project = accounts.add_project("Notes", &ada).await;
    accounts
        .projects
        .add_member(&project.id, &ben.id)
        .await
        .unwrap();
    let (_, late) = tokens
        .create(&ada, None, None, "late", TimeDelta::zero())
        .await
        .unwrap();
    let (_, of_ben) = tokens
        .create(&ben, Some(&project.id), None, "laptop", HOUR)
        .await
        .unwrap();
    let (_, of_ada) = tokens
        .create(&ada, Some(&project.id), None, "laptop", HOUR)
        .await
        .unwrap();

    assert!(tokens.find_owner(&late).await.unwrap().is_none());
    accounts
        .projects
        .remove_member(&project.id, &ben.id)
        .await
        .unwrap();
    assert!(tokens.find_owner(&of_ben).await.unwrap().is_none());
    assert!(tokens.find_owner(&of_ada).await.unwrap().is_some());
    accounts.projects.delete(&project.id).await.unwrap();
    assert!(tokens.find_owner(&of_ada).await.unwrap().is_none());
}

#[tokio::test]
async fn nobody_deletes_the_token_of_another() {
    let accounts = Accounts::create().await;
    let tokens = Tokens::new(accounts.db.clone());
    let ada = accounts.add_user("ada@example.com").await;
    let eve = accounts.add_user("eve@example.com").await;
    let (token, secret) = tokens
        .create(&ada, None, None, "laptop", HOUR)
        .await
        .unwrap();

    assert!(matches!(
        tokens.delete(&eve, &token.id).await,
        Err(AccountError::NotFound("token"))
    ));
    assert!(tokens.find_owner(&secret).await.unwrap().is_some());
    tokens.delete(&ada, &token.id).await.unwrap();
    assert!(tokens.find_owner(&secret).await.unwrap().is_none());
}
