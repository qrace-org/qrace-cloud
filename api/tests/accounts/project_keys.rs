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
use qrace_cloud::libs::crypto::{Key, KeyPair, KeyRing};
use qrace_cloud::services::accounts::{
    AccountError, Encryption, Keys, Member, Obstacle, OpenProject, Project, ProjectKeys, Sessions,
    Tokens, User,
};
use qrace_cloud::services::files::{FileError, Files, NewFile};

use crate::utils::accounts::Accounts;

const LABEL: &str = "a note";

/// A project that its owner has encrypted.
struct Encrypted {
    accounts: Accounts,
    keys: ProjectKeys,
    project: Project,
    ada: Person,
}

/// A user with a passphrase, in their browser.
struct Person {
    user: User,
    session: String,
    pair: KeyPair,
}

impl Encrypted {
    async fn create() -> Self {
        let accounts = Accounts::create().await;
        let ada = Person::create(&accounts, "ada@example.com").await;
        let project = accounts.add_project("Notes", &ada.user).await;
        let keys = ProjectKeys::new(accounts.db.clone());
        encrypt(&keys, ada.as_member(&project)).await;
        Self {
            accounts,
            keys,
            project,
            ada,
        }
    }

    /// Adds somebody to the project, who has not been confirmed.
    async fn add(&self, email: &str) -> Person {
        let person = Person::create(&self.accounts, email).await;
        let projects = &self.accounts.projects;
        let added = projects.add_member(&self.project.id, &person.user.id).await;
        added.unwrap();
        person
    }

    /// Adds somebody to the project, who can open it.
    async fn add_confirmed(&self, email: &str) -> Person {
        let person = self.add(email).await;
        self.confirm(&person).await;
        let code = self.describe(&person).await.project_code.unwrap();
        let member = person.as_member(&self.project);
        self.keys.accept(member, &code).await.unwrap();
        person
    }

    async fn confirm(&self, person: &Person) {
        let code = self.describe(person).await.own_code.unwrap();
        let ada = self.ada.as_member(&self.project);
        let confirmed = self.keys.confirm(ada, &person.user.id, &code).await;
        confirmed.unwrap();
    }

    async fn open(&self, person: &Person) -> Result<OpenProject, AccountError> {
        self.keys.open(person.as_member(&self.project)).await
    }

    async fn describe(&self, person: &Person) -> Encryption {
        let member = person.as_member(&self.project);
        self.keys.describe(member).await.unwrap()
    }

    async fn run(&self, statement: &str) {
        let statement = sqlx::AssertSqlSafe(statement.to_owned());
        let pool = self.accounts.db.pool();
        sqlx::query(statement).execute(pool).await.unwrap();
    }
}

impl Person {
    async fn create(accounts: &Accounts, email: &str) -> Self {
        let user = accounts.add_user(email).await;
        let sessions = Sessions::new(accounts.db.clone(), TimeDelta::hours(1));
        let session = sessions.begin(&user).await.unwrap();
        let pair = set_passphrase(accounts, &user, &session).await;
        Self {
            user,
            session,
            pair,
        }
    }

    fn as_member<'a>(&'a self, project: &'a Project) -> Member<'a> {
        Member {
            project_id: &project.id,
            user_id: &self.user.id,
            token_id: None,
            pair: Some(&self.pair),
        }
    }
}

async fn set_passphrase(accounts: &Accounts, user: &User, session: &str) -> KeyPair {
    let keys = Keys::new(accounts.db.clone());
    let set = keys
        .set_passphrase(&user.id, session, "correct horse battery")
        .await;
    set.unwrap();
    keys.open_in_session(session).await.unwrap().unwrap()
}

/// Encrypts a project with nothing in it.
async fn encrypt(keys: &ProjectKeys, member: Member<'_>) {
    let conversion = keys.begin_encryption(member).await.unwrap();
    conversion.transaction.commit().await.unwrap();
}

fn read_obstacle(opened: Result<OpenProject, AccountError>) -> Option<Obstacle> {
    match opened {
        Err(AccountError::Closed(obstacle)) => Some(obstacle),
        _ => None,
    }
}

#[tokio::test]
async fn a_project_is_not_encrypted_for_keys_that_were_deleted_meanwhile() {
    let accounts = Accounts::create().await;
    let ada = Person::create(&accounts, "ada@example.com").await;
    let project = accounts.add_project("Notes", &ada.user).await;
    let keys = Keys::new(accounts.db.clone());
    keys.delete_passphrase(&ada.user.id).await.unwrap();

    let project_keys = ProjectKeys::new(accounts.db.clone());
    let begun = project_keys.begin_encryption(ada.as_member(&project)).await;

    let obstacle = read_obstacle(begun.map(|conversion| conversion.after));
    assert_eq!(obstacle, Some(Obstacle::NoPassphrase));
}

#[tokio::test]
async fn a_disabled_member_does_not_stand_in_for_the_last_one_who_can_open_a_project() {
    let encrypted = Encrypted::create().await;
    let eve = encrypted.add_confirmed("eve@example.com").await;
    let (ada, keys) = (
        &encrypted.ada.user.id,
        Keys::new(encrypted.accounts.db.clone()),
    );
    let disable = format!(
        "UPDATE users SET is_active = 0 WHERE id = '{}'",
        eve.user.id
    );
    encrypted.run(&disable).await;

    let refused = keys.delete_passphrase(ada).await;
    encrypted.run("UPDATE users SET is_active = 0").await;
    let lost = encrypted.keys.list_only_opened_by(ada).await.unwrap();

    assert!(
        matches!(refused, Err(AccountError::Conflict(_))),
        "{refused:?}"
    );
    let lost: Vec<_> = lost
        .iter()
        .map(|lost| (&lost.id, lost.has_others))
        .collect();
    assert_eq!(lost, [(&encrypted.project.id, true)]);
}

#[tokio::test]
async fn a_member_opens_a_project_once_both_have_compared_codes() {
    let encrypted = Encrypted::create().await;
    let (keys, project) = (&encrypted.keys, &encrypted.project);
    let bob = encrypted.add("bob@example.com").await;
    let sealed = encrypted.open(&encrypted.ada).await.unwrap();
    let sealed = sealed.seal("bell", LABEL);

    let first = encrypted.describe(&bob).await;
    let of_ada = encrypted.describe(&encrypted.ada).await;
    let code = first.own_code.unwrap();
    let ada = encrypted.ada.as_member(project);
    let wrong = keys.confirm(ada, &bob.user.id, "0000-0000").await;
    keys.confirm(ada, &bob.user.id, &code.to_uppercase())
        .await
        .unwrap();
    let second = encrypted.describe(&bob).await;
    let refused = keys.accept(bob.as_member(project), "0000-0000").await;
    let accepted = keys
        .accept(bob.as_member(project), &second.project_code.unwrap())
        .await;

    assert_eq!(first.obstacle, Some(Obstacle::Unconfirmed));
    assert_eq!(of_ada.waiting[0].code.as_ref(), Some(&code));
    assert!(matches!(wrong, Err(AccountError::Conflict(_))));
    assert_eq!(second.obstacle, Some(Obstacle::Unaccepted));
    assert!(matches!(refused, Err(AccountError::Conflict(_))));
    accepted.unwrap();
    let opened = encrypted.open(&bob).await.unwrap();
    assert_eq!(opened.open(sealed, LABEL).unwrap(), "bell");
    assert_eq!(encrypted.describe(&encrypted.ada).await.waiting, []);
}

#[tokio::test]
async fn what_comes_after_somebody_has_left_does_not_open_with_what_they_had() {
    let encrypted = Encrypted::create().await;
    let (accounts, id) = (&encrypted.accounts, &encrypted.project.id);
    let bob = encrypted.add_confirmed("bob@example.com").await;
    let cem = encrypted.add_confirmed("cem@example.com").await;
    let of_bob = encrypted.open(&bob).await.unwrap();
    let before = of_bob.seal("bell", LABEL);

    let projects = &accounts.projects;
    projects.remove_member(id, &bob.user.id).await.unwrap();
    // Cem comes first, and ada finds the key that cem has made.
    let of_cem = encrypted.open(&cem).await.unwrap();
    let after = of_cem.seal("ghz", LABEL);
    let of_ada = encrypted.open(&encrypted.ada).await.unwrap();

    assert!(of_bob.open(after.clone(), LABEL).is_err());
    let mut connection = accounts.db.pool().acquire().await.unwrap();
    assert!(of_bob.check_current(&mut connection).await.is_err());
    assert!(of_ada.check_current(&mut connection).await.is_ok());
    for open in [of_cem, of_ada] {
        assert_eq!(open.open(before.clone(), LABEL).unwrap(), "bell");
        assert_eq!(open.open(after.clone(), LABEL).unwrap(), "ghz");
    }
    assert!(matches!(
        encrypted.open(&bob).await,
        Err(AccountError::NotFound("project"))
    ));
}

#[tokio::test]
async fn a_member_writes_nothing_in_the_clear_once_the_keys_were_deleted_behind_their_back() {
    let encrypted = Encrypted::create().await;
    encrypted.run("DELETE FROM project_keys").await;

    let opened = encrypted.open(&encrypted.ada).await;

    assert!(matches!(opened, Err(AccountError::Broken(_))), "{opened:?}");
}

#[tokio::test]
async fn nobody_writes_with_what_they_opened_before_the_keys_changed() {
    let encrypted = Encrypted::create().await;
    let (ada, db) = (&encrypted.ada, &encrypted.accounts.db);
    let bob = encrypted.add_confirmed("bob@example.com").await;
    let other = encrypted.accounts.add_project("Plain", &ada.user).await;
    let plain = encrypted.keys.open(ada.as_member(&other)).await.unwrap();
    let sealed = encrypted.open(ada).await.unwrap();
    encrypt(&encrypted.keys, ada.as_member(&other)).await;
    let projects = &encrypted.accounts.projects;
    let left = projects.remove_member(&encrypted.project.id, &bob.user.id);
    left.await.unwrap();

    for project in [&plain, &sealed] {
        let new = NewFile {
            project,
            user_id: &ada.user.id,
            path: "bell.qasm",
            content: "",
        };
        let created = Files::new(db.clone()).create(&new, 1000).await;
        assert!(matches!(
            created,
            Err(FileError::Project(AccountError::Conflict(_)))
        ));
    }
}

#[tokio::test]
async fn a_project_gets_another_key_after_an_account_was_deleted() {
    let encrypted = Encrypted::create().await;
    let bob = encrypted.add_confirmed("bob@example.com").await;
    let of_bob = encrypted.open(&bob).await.unwrap();
    let before = encrypted.open(&encrypted.ada).await.unwrap();

    let delete = format!("DELETE FROM users WHERE id = '{}'", bob.user.id);
    encrypted.run(&delete).await;

    let mut connection = encrypted.accounts.db.pool().acquire().await.unwrap();
    assert!(before.check_current(&mut connection).await.is_err());
    drop(connection);
    let after = encrypted.open(&encrypted.ada).await.unwrap();
    assert!(of_bob.open(after.seal("ghz", LABEL), LABEL).is_err());
}

#[tokio::test]
async fn who_leaves_and_comes_back_is_confirmed_again() {
    let encrypted = Encrypted::create().await;
    let bob = encrypted.add_confirmed("bob@example.com").await;
    let (id, projects) = (&encrypted.project.id, &encrypted.accounts.projects);

    // Nobody opens the project in between.
    projects.remove_member(id, &bob.user.id).await.unwrap();
    projects.add_member(id, &bob.user.id).await.unwrap();
    let opened = encrypted.open(&bob).await;
    let waiting = encrypted.describe(&encrypted.ada).await.waiting;

    assert_eq!(read_obstacle(opened), Some(Obstacle::Unconfirmed));
    assert_eq!(waiting.len(), 1);
    encrypted.confirm(&bob).await;
    let code = encrypted.describe(&bob).await.project_code.unwrap();
    let member = bob.as_member(&encrypted.project);
    encrypted.keys.accept(member, &code).await.unwrap();
    assert!(encrypted.open(&bob).await.unwrap().is_encrypted());
}

#[tokio::test]
async fn who_begins_with_other_keys_is_confirmed_again() {
    let encrypted = Encrypted::create().await;
    let mut bob = encrypted.add_confirmed("bob@example.com").await;
    let accounts = &encrypted.accounts;
    let keys = Keys::new(accounts.db.clone());

    keys.delete_passphrase(&bob.user.id).await.unwrap();
    let before = encrypted.describe(&encrypted.ada).await.waiting;
    bob.pair = set_passphrase(accounts, &bob.user, &bob.session).await;
    let opened = encrypted.open(&bob).await;

    assert_eq!(before[0].code, None);
    assert_eq!(read_obstacle(opened), Some(Obstacle::Unconfirmed));
    encrypted.confirm(&bob).await;
    let opened = encrypted.open(&bob).await;
    assert_eq!(read_obstacle(opened), Some(Obstacle::Unaccepted));
}

#[tokio::test]
async fn a_public_key_that_somebody_puts_in_place_of_a_members_is_given_nothing() {
    let encrypted = Encrypted::create().await;
    let bob = encrypted.add_confirmed("bob@example.com").await;
    let eve = KeyPair::generate();
    let swap = format!(
        "UPDATE user_keys SET public_key = '{}' WHERE user_id = '{}'",
        eve.public().as_str(),
        bob.user.id
    );

    encrypted.run(&swap).await;
    // Another key is made and given to who is left, and not to eve.
    encrypted.open(&encrypted.ada).await.unwrap();

    let as_bob = Member {
        pair: Some(&eve),
        ..bob.as_member(&encrypted.project)
    };
    let opened = encrypted.keys.open(as_bob).await;
    assert_eq!(read_obstacle(opened), Some(Obstacle::Unconfirmed));
}

#[tokio::test]
async fn a_member_does_not_take_a_key_that_does_not_follow_the_one_they_know() {
    let encrypted = Encrypted::create().await;
    let bob = encrypted.add_confirmed("bob@example.com").await;
    let (id, user_id) = (&encrypted.project.id, &bob.user.id);

    // Eve, who can write to the database, makes keys of her own, and does all with them that a member would.
    let mut keys = KeyRing::new(Key::generate());
    let first = keys.renew(&format!("project {id}"));
    let public = bob.pair.public();
    let holders = format!("{{\"{user_id}\": \"{}\"}}", public.as_str());
    let label = format!("who has the key of project {id}");
    let holders = keys.last().seal(holders.as_bytes(), &label);
    let label = format!("key 2 of project {id} for user {user_id}");
    let given = public.seal_key(keys.last(), &label).unwrap();
    for statement in [
        format!("DELETE FROM project_keys WHERE project_id = '{id}'"),
        format!(
            "INSERT INTO project_keys (project_id, generation, sealed_by_next, holders, created_at) VALUES ('{id}', 1, '{first}', NULL, 0), ('{id}', 2, NULL, '{holders}', 0)"
        ),
        format!(
            "UPDATE project_members SET sealed_key = '{given}' WHERE user_id = '{user_id}' AND project_id = '{id}'"
        ),
    ] {
        encrypted.run(&statement).await;
    }

    let opened = encrypted.open(&bob).await;
    assert!(matches!(opened, Err(AccountError::Broken(_))), "{opened:?}");
    // Who knows no key yet would take it, if the code were not another than that of the members.
    let forget = format!("UPDATE project_members SET known_key = NULL WHERE user_id = '{user_id}'");
    encrypted.run(&forget).await;
    let opened = encrypted.open(&bob).await;
    assert_eq!(read_obstacle(opened), Some(Obstacle::Unaccepted));
}

#[tokio::test]
async fn who_gives_no_passphrase_is_told_what_is_missing() {
    let encrypted = Encrypted::create().await;
    let accounts = &encrypted.accounts;
    let dan = accounts.add_user("dan@example.com").await;
    let id = &encrypted.project.id;
    accounts.projects.add_member(id, &dan.id).await.unwrap();
    let eve = accounts.add_user("eve@example.com").await;

    let mut found = Vec::new();
    for user in [&encrypted.ada.user, &dan, &eve] {
        let member = Member {
            project_id: id,
            user_id: &user.id,
            token_id: None,
            pair: None,
        };
        found.push(read_obstacle(encrypted.keys.open(member).await));
    }

    let expected = [Some(Obstacle::Locked), Some(Obstacle::NoPassphrase), None];
    assert_eq!(found, expected);
}

#[tokio::test]
async fn a_token_that_a_member_makes_opens_the_project_until_it_ends() {
    let encrypted = Encrypted::create().await;
    let (ada, project) = (&encrypted.ada, &encrypted.project);
    let bob = encrypted.add_confirmed("bob@example.com").await;
    let keys = Keys::new(encrypted.accounts.db.clone());
    let tokens = Tokens::new(encrypted.accounts.db.clone());
    let before = encrypted.open(ada).await.unwrap().seal("bell", LABEL);

    let hour = TimeDelta::hours(1);
    let made = tokens.create(
        &ada.user,
        Some(&project.id),
        Some(&ada.pair),
        "laptop",
        hour,
    );
    let (token, secret) = made.await.unwrap();
    let pair = keys.open_with_token(&secret).await.unwrap().unwrap();
    let as_program = Member {
        token_id: Some(&token.id),
        pair: Some(&pair),
        ..ada.as_member(project)
    };
    let of_token = encrypted.keys.open(as_program).await.unwrap();
    // The program comes first after bob has left, and ada finds the key that it has made.
    let left = &encrypted.accounts.projects;
    left.remove_member(&project.id, &bob.user.id).await.unwrap();
    let after = encrypted.keys.open(as_program).await.unwrap();
    let sealed = after.seal("ghz", LABEL);
    let of_ada = encrypted.keys.open(ada.as_member(project)).await.unwrap();

    assert_eq!(of_token.open(before, LABEL).unwrap(), "bell");
    assert!(after.is_renewed());
    assert_eq!(of_ada.open(sealed, LABEL).unwrap(), "ghz");
    let other = Member {
        token_id: Some("another"),
        ..as_program
    };
    assert!(encrypted.keys.open(other).await.is_err());
    tokens.delete(&ada.user, &token.id).await.unwrap();
    let later = encrypted.keys.open(ada.as_member(project)).await.unwrap();
    assert!(after.open(later.seal("w", LABEL), LABEL).is_err());
}

#[tokio::test]
async fn a_token_that_has_run_out_opens_nothing_that_comes_later() {
    let encrypted = Encrypted::create().await;
    let (ada, project) = (&encrypted.ada, &encrypted.project);
    let tokens = Tokens::new(encrypted.accounts.db.clone());
    let made = tokens.create(
        &ada.user,
        Some(&project.id),
        Some(&ada.pair),
        "laptop",
        TimeDelta::hours(1),
    );
    made.await.unwrap();
    let before = encrypted.open(ada).await.unwrap();

    encrypted.run("UPDATE tokens SET expires_at = 1").await;
    let after = encrypted.open(ada).await.unwrap();

    assert!(!before.is_renewed() && after.is_renewed());
    assert!(before.open(after.seal("ghz", LABEL), LABEL).is_err());
}

#[tokio::test]
async fn only_who_opens_a_project_makes_a_token_for_it() {
    let encrypted = Encrypted::create().await;
    let (ada, project) = (&encrypted.ada, &encrypted.project);
    let bob = encrypted.add("bob@example.com").await;
    let tokens = Tokens::new(encrypted.accounts.db.clone());

    for (person, pair, expected) in [
        (ada, None, Obstacle::Locked),
        (&bob, Some(&bob.pair), Obstacle::Unconfirmed),
    ] {
        let hour = TimeDelta::hours(1);
        let made = tokens.create(&person.user, Some(&project.id), pair, "laptop", hour);
        let Err(AccountError::Closed(obstacle)) = made.await else {
            panic!("a token was made");
        };
        assert_eq!(obstacle, expected);
        assert!(tokens.list(&person.user, 0, 10).await.unwrap().is_empty());
    }
}
