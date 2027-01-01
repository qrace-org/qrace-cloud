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

use qrace_cloud::services::accounts::{AccountError, Project, ProjectChange};

use crate::utils::accounts::Accounts;

#[tokio::test]
async fn a_stranger_is_not_told_that_a_project_exists() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    let eve = accounts.add_user("eve@example.com").await;
    let project = accounts.add_project("Notes", &ada).await;

    for answer in [
        accounts.projects.get_for(&eve, &project.id).await,
        accounts.projects.get_to_change(&eve, &project.id).await,
        accounts.projects.get_for(&eve, "no-such-id").await,
    ] {
        assert!(
            matches!(answer, Err(AccountError::NotFound("project"))),
            "{answer:?}"
        );
    }
    assert!(
        accounts
            .projects
            .list(Some(&eve.id), 0, 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn a_member_sees_a_project_and_only_its_owner_changes_it() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    let ben = accounts.add_user("ben@example.com").await;
    let project = accounts.add_project("Notes", &ada).await;

    accounts
        .projects
        .add_member(&project.id, &ben.id)
        .await
        .unwrap();
    accounts
        .projects
        .add_member(&project.id, &ben.id)
        .await
        .unwrap();

    assert_eq!(
        accounts
            .projects
            .list_members(&project.id)
            .await
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        accounts.projects.get_for(&ben, &project.id).await.unwrap(),
        Project {
            member_count: 2,
            ..project.clone()
        }
    );
    let refused = accounts.projects.get_to_change(&ben, &project.id).await;
    assert!(matches!(refused, Err(AccountError::Refused(_))));
    assert!(
        accounts
            .projects
            .get_to_change(&ada, &project.id)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn a_change_leaves_what_it_does_not_name() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    let ben = accounts.add_user("ben@example.com").await;
    let project = accounts.add_project("Notes", &ada).await;
    let change = ProjectChange {
        owner_id: Some(ben.id.clone()),
        added_qpu_seconds: Some(-90.5),
        is_pulse_allowed: Some(true),
        ..Default::default()
    };

    let changed = accounts
        .projects
        .change(&project.id, &change)
        .await
        .unwrap();

    assert_eq!((changed.name.as_str(), changed.is_active), ("Notes", true));
    assert_eq!(changed.owner_id, ben.id);
    assert!(changed.is_pulse_allowed);
    assert!((changed.qpu_seconds + 30.5).abs() < 1e-9);
    assert!(
        accounts
            .projects
            .is_member(&project.id, &ben.id)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn two_projects_do_not_share_a_name() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    accounts.add_project("Notes", &ada).await;
    let other = accounts.add_project("Other", &ada).await;

    let second = accounts.projects.create("Notes", "", &ada.id, 0.0).await;
    let change = ProjectChange {
        name: Some("Notes".to_owned()),
        ..Default::default()
    };
    let renamed = accounts.projects.change(&other.id, &change).await;

    assert!(matches!(second, Err(AccountError::Conflict(_))));
    assert!(matches!(renamed, Err(AccountError::Conflict(_))));
}

#[tokio::test]
async fn a_personal_project_stays_with_its_user() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    let ben = accounts.add_user("ben@example.com").await;
    accounts.projects.ensure_personal(&ada, 10.0).await.unwrap();
    accounts.projects.ensure_personal(&ada, 10.0).await.unwrap();

    let own = accounts.projects.list(Some(&ada.id), 0, 10).await.unwrap();
    let to_ben = ProjectChange {
        owner_id: Some(ben.id.clone()),
        ..Default::default()
    };
    let renamed = ProjectChange {
        name: Some("ben@example.com".to_owned()),
        ..Default::default()
    };

    assert_eq!(own.len(), 1);
    for change in [to_ben, renamed] {
        assert!(matches!(
            accounts.projects.change(&own[0].id, &change).await,
            Err(AccountError::Conflict(_))
        ));
    }
    assert!(matches!(
        accounts.projects.delete(&own[0].id).await,
        Err(AccountError::Conflict(_))
    ));
    assert!(matches!(
        accounts.projects.add_member(&own[0].id, &ben.id).await,
        Err(AccountError::Conflict(_))
    ));
    assert!(matches!(
        accounts.projects.remove_member(&own[0].id, &ada.id).await,
        Err(AccountError::Conflict(_))
    ));
}

#[tokio::test]
async fn nobody_takes_the_name_of_anothers_personal_project() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    let ben = accounts.add_user("ben@example.com").await;
    accounts.add_project("ben@example.com", &ada).await;

    accounts.projects.ensure_personal(&ben, 10.0).await.unwrap();

    let own = accounts.projects.get_personal(&ben).await.unwrap();
    assert_eq!(own.name, "ben@example.com");
}

#[tokio::test]
async fn a_project_that_runs_out_of_time_is_found_once_each_time() {
    let accounts = Accounts::create().await;
    let ada = accounts.add_user("ada@example.com").await;
    let project = accounts.add_project("Notes", &ada).await;
    let find_after = async |added_seconds: f64| {
        let change = ProjectChange {
            added_qpu_seconds: Some(added_seconds),
            ..Default::default()
        };
        let projects = &accounts.projects;
        projects.change(&project.id, &change).await.unwrap();
        projects.find_running_out(20.0).await.unwrap().len()
    };

    for (added_seconds, count) in [
        (0.0, 0),
        (-45.0, 1),
        (-1.0, 0),
        (-20.0, 1),
        (-1.0, 0),
        (100.0, 0),
        (-200.0, 1),
    ] {
        assert_eq!(find_after(added_seconds).await, count, "{added_seconds}");
    }
}
