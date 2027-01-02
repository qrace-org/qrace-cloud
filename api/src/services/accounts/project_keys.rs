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

//! The keys of encrypted projects, which only their members open, and the tokens that they make for them.
//!
//! A project's key is encrypted for the public key of each member, by another member who has compared the code of that key with
//! them. A token gets it from the member who makes it. A list of who was given it is encrypted with it, so nobody puts another public key in place of a member's. A member
//! notes the project's key with one that only their private key gives, and takes another one only if it follows that.

use std::collections::{BTreeMap, HashMap};

use chrono::Utc;
use sqlx::{Any, AnyConnection, Row, Transaction};

use crate::libs::crypto::{JobKey, Key, KeyPair, KeyRing, PublicKey};
use crate::libs::db::Db;
use crate::libs::db::time::to_millis;
use crate::services::accounts::clear_copies::forget_clear_copies;
use crate::services::accounts::error::AccountError;

/// What the name of a token begins with where it stands beside the ids of users.
const TOKEN: &str = "token ";
/// Who can open encrypted projects: the members who were given the key of one and have a passphrase, unless they are disabled.
const OPENERS: &str = "SELECT project_id, project_members.user_id FROM project_members \
     JOIN user_keys ON user_keys.user_id = project_members.user_id JOIN users ON users.id = project_members.user_id \
     WHERE (sealed_key IS NOT NULL OR known_key IS NOT NULL) AND is_active = 1";

/// A project that one may work in, with what opens its contents if they are encrypted.
#[derive(Debug, Clone)]
pub struct OpenProject {
    id: String,
    keys: Option<KeyRing>,
    is_renewed: bool,
}

/// Why somebody cannot open what is in an encrypted project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// They ask with a token that was not made for the project, or not since it is encrypted.
    Program,
    /// They have no passphrase.
    NoPassphrase,
    /// They have not given their passphrase in this browser.
    Locked,
    /// No member has confirmed their key yet.
    Unconfirmed,
    /// They have not compared the code of the project's key yet.
    Unaccepted,
    /// Its owner has not opened it since it was created, which makes its key.
    Unopened,
}

/// How a project is encrypted, as one of its members sees it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Encryption {
    pub is_encrypted: bool,
    /// Why the member cannot open it, if they cannot.
    pub obstacle: Option<Obstacle>,
    /// The code of the member's own key, while another one has to confirm it.
    pub own_code: Option<String>,
    /// The code of the project's key, for those who have that.
    pub project_code: Option<String>,
    /// The members who wait for the project's key, if the one who asks can give it to them.
    pub waiting: Vec<WaitingMember>,
    /// The fingerprints of the runners that the members have sent jobs to, by device, if the one who asks can open the project.
    pub runners: BTreeMap<String, String>,
    /// Whether the project has got another key just now, whose code the others do not know yet.
    pub is_renewed: bool,
}

/// A member who has not got the project's key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingMember {
    pub user_id: String,
    pub email: String,
    /// The code of their key, if they have a passphrase.
    pub code: Option<String>,
}

/// An encrypted project that only one user can open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostProject {
    pub id: String,
    pub name: String,
    /// Whether it has other members, who would lose it.
    pub has_others: bool,
}

/// The keys of the projects.
#[derive(Debug, Clone)]
pub struct ProjectKeys {
    db: Db,
}

/// A change to how a project is stored. Nothing of it is there, and all who write into the project wait, until the transaction has
/// ended.
#[derive(Debug)]
pub struct Conversion {
    pub transaction: Transaction<'static, Any>,
    /// Opens what the project has, and writes it as it is now.
    pub before: OpenProject,
    /// Writes as from now on.
    pub after: OpenProject,
}

/// Who asks for the keys of a project.
#[derive(Debug, Clone, Copy)]
pub struct Member<'a> {
    pub project_id: &'a str,
    pub user_id: &'a str,
    /// The token that they ask with, if it is for the project.
    pub token_id: Option<&'a str>,
    /// Their keys, or those of the token, if they are open.
    pub pair: Option<&'a KeyPair>,
}

/// Who was given the key of a project, by [`Member::name`], with the public key that it was encrypted for.
type Holders = HashMap<String, String>;

/// The fingerprints of the runners that the members of a project have sent jobs to, by device.
type Runners = BTreeMap<String, String>;

/// The members of a project, by their ids, and the tokens that were made for it, by their names.
type Members = HashMap<String, MemberKeys>;

/// What the database has of the keys of a member or a token.
struct MemberKeys {
    /// Theirs, if they have a passphrase.
    public: Option<String>,
    /// Whether they have the project's key, as they have not if they left and came back.
    is_given: bool,
}

/// What the database has of a project's keys.
struct KeptKeys {
    /// Those before the last one, each encrypted with the next, the oldest first.
    older: Vec<String>,
    sealed_holders: String,
    sealed_runners: String,
}

/// What a member has of a project's keys.
enum Found {
    Open(KeyRing),
    /// It is theirs, but they have not noted it: it came after the one that they know.
    Renewed(KeyRing),
    /// They have no key from before to tell that it is the right one.
    Unaccepted(KeyRing),
    Unconfirmed,
}

impl Obstacle {
    /// Tells the one who asks what to do about it.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::Program => {
                "the project is encrypted: its files open in a browser only, and its jobs also with a token that a member made for it"
            }
            Self::NoPassphrase => "the project is encrypted: set a passphrase first",
            Self::Locked => "the project is encrypted: give your passphrase in this browser",
            Self::Unconfirmed => "the project is encrypted: a member has to confirm your key first",
            Self::Unaccepted => "the project is encrypted: compare the code of its key first",
            Self::Unopened => "the project is encrypted: its owner has to open it first",
        }
    }
}

impl Member<'_> {
    /// Who has the project's key, among users and tokens.
    fn name(&self) -> String {
        match self.token_id {
            Some(id) => name_token(id),
            None => self.user_id.to_owned(),
        }
    }
}

impl OpenProject {
    /// A project that is not encrypted.
    fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            keys: None,
            is_renewed: false,
        }
    }

    /// The id of the project.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether its contents are encrypted.
    #[must_use]
    pub fn is_encrypted(&self) -> bool {
        self.keys.is_some()
    }

    /// Whether it has got another key as it was opened, which its members who look are to be told of.
    #[must_use]
    pub fn is_renewed(&self) -> bool {
        self.is_renewed
    }

    /// Writes a content as the project stores it. The label says what it is, and is needed to read it.
    #[must_use]
    pub fn seal(&self, content: &str, label: &str) -> String {
        match &self.keys {
            Some(keys) => keys.seal(content.as_bytes(), label),
            None => content.to_owned(),
        }
    }

    /// Reads a content that was written with [`OpenProject::seal`].
    ///
    /// # Errors
    ///
    /// Fails if it was not, if the label is another, or if the project has got another key since it was opened.
    pub fn open(&self, sealed: String, label: &str) -> Result<String, AccountError> {
        let Some(keys) = &self.keys else {
            return Ok(sealed);
        };
        if keys.is_behind(&sealed) {
            return Err(changed_meanwhile());
        }
        let broken = || AccountError::Broken(format!("{label} of project {}", self.id));
        let content = keys.open(&sealed, label).map_err(|_| broken())?;
        String::from_utf8(content.to_vec()).map_err(|_| broken())
    }

    /// Encrypts the key of one of its jobs. None if the project is not encrypted.
    #[must_use]
    pub fn seal_job_key(&self, key: &JobKey) -> Option<String> {
        self.keys.as_ref().map(|keys| key.seal_with(keys))
    }

    /// Opens the key of one of its jobs.
    ///
    /// # Errors
    ///
    /// Fails as [`OpenProject::open`] does, or if the project is not encrypted, which then is not that of the job.
    pub fn open_job_key(&self, job_id: &str, sealed: &str) -> Result<JobKey, AccountError> {
        let broken = || AccountError::Broken(format!("the key of job {job_id}"));
        let keys = self.keys.as_ref().ok_or_else(broken)?;
        if keys.is_behind(sealed) {
            return Err(changed_meanwhile());
        }
        JobKey::open_with(keys, job_id, sealed).map_err(|_| broken())
    }

    /// Refuses to write if the project has been encrypted, or has got or needs another key, since it was opened. It holds until the
    /// transaction has ended if that keeps the row of the project.
    ///
    /// # Errors
    ///
    /// Fails then, or if the database does.
    pub async fn check_current(&self, connection: &mut AnyConnection) -> Result<(), AccountError> {
        let kept = find_kept(connection, &self.id).await?;
        let is_current = match (&self.keys, kept) {
            (None, None) => true,
            (Some(keys), Some(kept)) if kept.older.len() + 1 == keys.generation() => {
                let holders = open_holders(keys, &kept, &self.id)?;
                !has_leaver(&holders, &list_all(connection, &self.id).await?)
            }
            _ => false,
        };
        if is_current {
            Ok(())
        } else {
            Err(changed_meanwhile())
        }
    }
}

impl ProjectKeys {
    /// The keys in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// Begins to encrypt a project for a member. The others wait until they are confirmed.
    ///
    /// # Errors
    ///
    /// Fails if it is encrypted already, or if the keys of the one who asks are not open.
    pub async fn begin_encryption(&self, member: Member<'_>) -> Result<Conversion, AccountError> {
        let mut transaction = self.begin(member.project_id).await?;
        check_member(&mut transaction, member).await?;
        let Some(pair) = member.pair else {
            let obstacle = find_closed(&mut transaction, member).await?;
            return Err(AccountError::Closed(obstacle));
        };
        if find_kept(&mut transaction, member.project_id)
            .await?
            .is_some()
        {
            return Err(AccountError::Conflict(
                "the project is encrypted already".to_owned(),
            ));
        }
        let keys = make_key(&mut transaction, member, pair).await?;
        let before = OpenProject::new(member.project_id);
        let after = OpenProject {
            keys: Some(keys),
            ..before.clone()
        };
        Ok(Conversion {
            transaction,
            before,
            after,
        })
    }

    /// Begins to store a project in the clear again, for a member who can open it. Its keys are gone then.
    ///
    /// # Errors
    ///
    /// Fails if it is not encrypted, or if the one who asks cannot open it.
    pub async fn begin_decryption(&self, member: Member<'_>) -> Result<Conversion, AccountError> {
        let project_id = member.project_id;
        let mut transaction = self.begin(project_id).await?;
        check_member(&mut transaction, member).await?;
        let Some(pair) = member.pair else {
            let obstacle = find_closed(&mut transaction, member).await?;
            return Err(AccountError::Closed(obstacle));
        };
        let keys = settle(&mut transaction, member, pair).await?;
        for statement in [
            "DELETE FROM project_keys WHERE project_id = $1",
            "UPDATE project_members SET sealed_key = NULL, known_key = NULL WHERE project_id = $1",
            "UPDATE tokens SET given_key = NULL, known_key = NULL WHERE project_id = $1",
        ] {
            sqlx::query(statement)
                .bind(project_id)
                .execute(&mut *transaction)
                .await?;
        }
        forget_clear_copies(&mut transaction, project_id).await?;
        let after = OpenProject::new(project_id);
        let before = OpenProject {
            keys: Some(keys),
            ..after.clone()
        };
        Ok(Conversion {
            transaction,
            before,
            after,
        })
    }

    /// Opens a project for one of its members. If somebody who had its key has left, it gets another one first.
    ///
    /// # Errors
    ///
    /// Fails if they are no member, or if they cannot open it, with what keeps them from it.
    pub async fn open(&self, member: Member<'_>) -> Result<OpenProject, AccountError> {
        let id = member.project_id.to_owned();
        let mut connection = self.db.pool().acquire().await?;
        check_member(&mut connection, member).await?;
        let kept = find_kept(&mut connection, member.project_id).await?;
        if kept.is_none() && !is_awaited(&mut connection, member.project_id).await? {
            check_keyless(&mut connection, member).await?;
            return Ok(OpenProject::new(&id));
        }
        let Some(pair) = member.pair else {
            return Err(AccountError::Closed(
                find_closed(&mut connection, member).await?,
            ));
        };
        // Most requests change nothing, and need not wait for each other.
        if let Some(kept) = &kept
            && let Ok(Found::Open(keys)) = find_keys(&mut connection, member, pair, kept).await
        {
            let members = list_all(&mut connection, member.project_id).await?;
            let holders = open_holders(&keys, kept, member.project_id);
            if holders.is_ok_and(|holders| !has_leaver(&holders, &members)) {
                return Ok(OpenProject {
                    id,
                    keys: Some(keys),
                    is_renewed: false,
                });
            }
        }
        drop(connection);
        let mut transaction = self.begin(member.project_id).await?;
        let keys = settle(&mut transaction, member, pair).await?;
        transaction.commit().await?;
        Ok(OpenProject {
            id,
            is_renewed: kept.is_none_or(|kept| keys.generation() > kept.older.len() + 1),
            keys: Some(keys),
        })
    }

    /// Tells a member how a project is encrypted, and what they or others still have to do.
    ///
    /// # Errors
    ///
    /// Fails if they are no member, or if the database does.
    pub async fn describe(&self, member: Member<'_>) -> Result<Encryption, AccountError> {
        let (obstacle, keys, is_renewed) = match self.open(member).await {
            Ok(OpenProject { keys: None, .. }) => return Ok(Encryption::default()),
            Ok(OpenProject {
                keys, is_renewed, ..
            }) => (None, keys, is_renewed),
            Err(AccountError::Closed(obstacle)) => (Some(obstacle), None, false),
            Err(error) => return Err(error),
        };
        let mut encryption = Encryption {
            is_encrypted: true,
            is_renewed,
            obstacle,
            ..Encryption::default()
        };
        let mut connection = self.db.pool().acquire().await?;
        if let Some(keys) = keys {
            encryption.project_code = Some(keys.last().write_code());
            encryption.waiting = list_waiting(&mut connection, member.project_id, &keys).await?;
            let kept = find_kept(&mut connection, member.project_id).await?;
            let kept = kept.ok_or_else(changed_meanwhile)?;
            encryption.runners = open_runners(&keys, &kept, member.project_id)?;
        } else if let (Some(Obstacle::Unconfirmed), Some(pair)) = (obstacle, member.pair) {
            encryption.own_code = Some(pair.public().write_code());
        } else if let (Some(Obstacle::Unaccepted), Some(pair)) = (obstacle, member.pair)
            && let Some(kept) = find_kept(&mut connection, member.project_id).await?
            && let Found::Unaccepted(keys) = find_keys(&mut connection, member, pair, &kept).await?
        {
            encryption.project_code = Some(keys.last().write_code());
        }
        Ok(encryption)
    }

    /// Lists the encrypted projects, by name, that nobody could open any more without a user.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_only_opened_by(
        &self,
        user_id: &str,
    ) -> Result<Vec<LostProject>, AccountError> {
        let mut connection = self.db.pool().acquire().await?;
        list_lost(&mut connection, user_id).await
    }

    /// Gives the key of a project to another member, whose key has the code that the one who asks has compared with them.
    ///
    /// # Errors
    ///
    /// Fails if the one who asks cannot open the project, if the other is no member with a passphrase, or if their key has another
    /// code.
    pub async fn confirm(
        &self,
        member: Member<'_>,
        user_id: &str,
        code: &str,
    ) -> Result<(), AccountError> {
        let mut transaction = self.begin(member.project_id).await?;
        check_member(&mut transaction, member).await?;
        let pair = member.pair.ok_or(AccountError::Closed(Obstacle::Locked))?;
        let keys = settle(&mut transaction, member, pair).await?;
        let members = list_members(&mut transaction, member.project_id).await?;
        let public = members
            .get(user_id)
            .ok_or(AccountError::NotFound("member"))?
            .public
            .clone()
            .ok_or_else(|| AccountError::Conflict("they have no passphrase yet".to_owned()))?;
        let public = PublicKey::from(public);
        if !is_same_code(&public.write_code(), code) {
            return Err(AccountError::Conflict(
                "their key has another code: compare it again".to_owned(),
            ));
        }
        let kept = find_kept(&mut transaction, member.project_id).await?;
        let kept = kept.ok_or_else(changed_meanwhile)?;
        let mut holders = open_holders(&keys, &kept, member.project_id)?;
        if holders.get(user_id).is_some_and(|k| k == public.as_str()) {
            return Ok(());
        }
        holders.insert(user_id.to_owned(), public.as_str().to_owned());
        write_holders(&mut transaction, member.project_id, &keys, &holders).await?;
        give_key(&mut transaction, member.project_id, user_id, &public, &keys).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Takes the key of a project that a member was given, once they have compared its code with another member.
    ///
    /// # Errors
    ///
    /// Fails if they were given none, or if it has another code.
    pub async fn accept(&self, member: Member<'_>, code: &str) -> Result<(), AccountError> {
        let mut transaction = self.begin(member.project_id).await?;
        check_member(&mut transaction, member).await?;
        let pair = member.pair.ok_or(AccountError::Closed(Obstacle::Locked))?;
        let kept = find_kept(&mut transaction, member.project_id).await?;
        let kept = kept.ok_or(AccountError::NotFound("key"))?;
        match find_keys(&mut transaction, member, pair, &kept).await? {
            Found::Unaccepted(keys) if is_same_code(&keys.last().write_code(), code) => {
                note_key(&mut transaction, member, pair, &keys).await?;
                transaction.commit().await?;
                Ok(())
            }
            Found::Unaccepted(_) => Err(AccountError::Conflict(
                "the key of the project has another code: compare it again".to_owned(),
            )),
            Found::Unconfirmed => Err(AccountError::Closed(Obstacle::Unconfirmed)),
            Found::Open(_) | Found::Renewed(_) => Ok(()),
        }
    }

    /// Makes sure that the runner of a device is the one that the members have sent jobs to. The first one is noted as such.
    ///
    /// # Errors
    ///
    /// Fails if the device has another one, until a member has taken it with [`ProjectKeys::accept_runner`].
    pub async fn check_runner(
        &self,
        project: &OpenProject,
        device: &str,
        fingerprint: &str,
    ) -> Result<(), AccountError> {
        let Some(keys) = &project.keys else {
            return Ok(());
        };
        let mut connection = self.db.pool().acquire().await?;
        let kept = find_kept(&mut connection, &project.id).await?;
        drop(connection);
        let kept = kept.ok_or_else(changed_meanwhile)?;
        check_generation(keys, &kept)?;
        match open_runners(keys, &kept, &project.id)?.get(device) {
            Some(known) if known == fingerprint => Ok(()),
            Some(_) => Err(AccountError::Conflict(format!(
                "{device} has another computer than when the project last sent it a job: a member has to accept it in a browser"
            ))),
            None => self.note_runner(project, keys, device, fingerprint).await,
        }
    }

    /// Takes the runner that a device has now as the one that the members send jobs to, whose fingerprint the one who asks has seen.
    ///
    /// # Errors
    ///
    /// Fails if the project is not encrypted, or has changed since it was opened.
    pub async fn accept_runner(
        &self,
        project: &OpenProject,
        device: &str,
        fingerprint: &str,
    ) -> Result<(), AccountError> {
        let Some(keys) = &project.keys else {
            return Err(AccountError::Conflict(
                "the project is not encrypted".to_owned(),
            ));
        };
        self.note_runner(project, keys, device, fingerprint).await
    }

    async fn note_runner(
        &self,
        project: &OpenProject,
        keys: &KeyRing,
        device: &str,
        fingerprint: &str,
    ) -> Result<(), AccountError> {
        let mut transaction = self.begin(&project.id).await?;
        project.check_current(&mut transaction).await?;
        let kept = find_kept(&mut transaction, &project.id).await?;
        let kept = kept.ok_or_else(changed_meanwhile)?;
        let mut runners = open_runners(keys, &kept, &project.id)?;
        runners.insert(device.to_owned(), fingerprint.to_owned());
        sqlx::query(
            "UPDATE project_keys SET devices = $1 WHERE project_id = $2 AND generation = $3",
        )
        .bind(seal_runners(&project.id, keys, &runners))
        .bind(&project.id)
        .bind(to_number(keys.generation()))
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Begins a change to the keys of a project. Another one, and who writes into the project, waits until it is done.
    async fn begin(&self, project_id: &str) -> Result<Transaction<'static, Any>, AccountError> {
        let mut transaction = self.db.begin().await?;
        lock_project(&mut transaction, project_id).await?;
        Ok(transaction)
    }
}

/// Refuses to let a member out of an encrypted project that nobody could open any more without them. The caller keeps the row of the
/// project, so that of two who leave at once the second one is refused.
///
/// # Errors
///
/// Fails then, or if the database does.
pub(crate) async fn check_may_leave(
    connection: &mut AnyConnection,
    project_id: &str,
    user_id: &str,
) -> Result<(), AccountError> {
    // Who is disabled counts if they leave, as they may be the only one and be enabled again, but not if they are who would stay.
    let statement = format!(
        "SELECT COUNT(*) FROM project_members JOIN user_keys ON user_keys.user_id = project_members.user_id \
         WHERE project_id = $1 AND project_members.user_id = $2 AND (sealed_key IS NOT NULL OR known_key IS NOT NULL) \
         AND NOT EXISTS (SELECT 1 FROM ({OPENERS}) AS openers WHERE project_id = $1 AND user_id <> $2)"
    );
    let found: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
        .bind(project_id)
        .bind(user_id)
        .fetch_one(connection)
        .await?;
    if found != 0 {
        return Err(refuse_last("the encrypted project"));
    }
    Ok(())
}

/// Refuses that a user gives up their keys while there is a project with others in it that nobody could open any more. Of two who do so
/// at once, the second one is refused. Where they have nobody to confirm it is not refused, or who has lost their passphrase and the
/// recovery code could never set another one.
///
/// # Errors
///
/// Fails then, or if the database does.
pub(crate) async fn check_may_drop_keys(
    connection: &mut AnyConnection,
    user_id: &str,
) -> Result<(), AccountError> {
    // In one order, so that two do not wait for each other.
    let statement = "SELECT project_id FROM project_members WHERE user_id = $1 ORDER BY project_id";
    let ids: Vec<String> = sqlx::query_scalar(statement)
        .bind(user_id)
        .fetch_all(&mut *connection)
        .await?;
    for id in ids {
        lock_project(connection, &id).await?;
    }
    let lost = list_lost(connection, user_id).await?;
    let shared = lost.iter().filter(|project| project.has_others);
    let names: Vec<_> = shared
        .map(|project| format!("“{}”", project.name))
        .collect();
    if names.is_empty() {
        return Ok(());
    }
    Err(refuse_last(&names.join(", ")))
}

/// Gives the key of a project to a new token of a member, if it is encrypted. It notes the key at once, as the member knows it.
///
/// # Errors
///
/// Fails if the project is encrypted and the member cannot open it.
pub(crate) async fn admit_token(
    connection: &mut AnyConnection,
    member: Member<'_>,
    token_id: &str,
    token_pair: &KeyPair,
) -> Result<(), AccountError> {
    let project_id = member.project_id;
    lock_project(connection, project_id).await?;
    if find_kept(connection, project_id).await?.is_none()
        && !is_awaited(connection, project_id).await?
    {
        return check_keyless(connection, member).await;
    }
    let Some(pair) = member.pair else {
        return Err(AccountError::Closed(find_closed(connection, member).await?));
    };
    let keys = settle(connection, member, pair).await?;
    let kept = find_kept(connection, project_id).await?;
    let kept = kept.ok_or_else(changed_meanwhile)?;
    let mut holders = open_holders(&keys, &kept, project_id)?;
    let public = token_pair.public().as_str().to_owned();
    holders.insert(name_token(token_id), public);
    write_holders(connection, project_id, &keys, &holders).await?;
    let token = Member {
        token_id: Some(token_id),
        ..member
    };
    note_key(connection, token, token_pair, &keys).await
}

fn refuse_last(projects: &str) -> AccountError {
    AccountError::Conflict(format!(
        "nobody else can open {projects}: confirm another member first"
    ))
}

/// Lists the encrypted projects, by name, that only one user can open. They may be disabled, as in [`check_may_leave`].
async fn list_lost(
    connection: &mut AnyConnection,
    user_id: &str,
) -> Result<Vec<LostProject>, AccountError> {
    let statement = format!(
        "SELECT id, name, (SELECT COUNT(*) FROM project_members WHERE project_id = projects.id AND user_id <> $1) AS other_count \
         FROM projects WHERE id IN (SELECT project_id FROM project_members JOIN user_keys ON user_keys.user_id = project_members.user_id \
         WHERE project_members.user_id = $1 AND (sealed_key IS NOT NULL OR known_key IS NOT NULL)) \
         AND id NOT IN (SELECT project_id FROM ({OPENERS}) AS openers WHERE user_id <> $1) ORDER BY name"
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
        .bind(user_id)
        .fetch_all(connection)
        .await?;
    let projects = rows.iter().map(|row| {
        Ok(LostProject {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            has_others: row.try_get::<i64, _>("other_count")? != 0,
        })
    });
    Ok(projects.collect::<Result<_, sqlx::Error>>()?)
}

/// Has others who change the keys of a project, or write into it, wait until the transaction has ended.
async fn lock_project(
    connection: &mut AnyConnection,
    project_id: &str,
) -> Result<(), AccountError> {
    sqlx::query("UPDATE projects SET is_active = is_active WHERE id = $1")
        .bind(project_id)
        .execute(connection)
        .await?;
    Ok(())
}

/// Whether a project that has no key is to get one before anything is stored in it.
async fn is_awaited(
    connection: &mut AnyConnection,
    project_id: &str,
) -> Result<bool, AccountError> {
    let statement = "SELECT is_encryption_awaited FROM projects WHERE id = $1";
    let is_awaited: Option<i64> = sqlx::query_scalar(statement)
        .bind(project_id)
        .fetch_optional(connection)
        .await?;
    Ok(is_awaited == Some(1))
}

/// Makes the first key of a project, which only the member who asks has then.
async fn make_key(
    connection: &mut AnyConnection,
    member: Member<'_>,
    pair: &KeyPair,
) -> Result<KeyRing, AccountError> {
    let project_id = member.project_id;
    check_keyless(connection, member).await?;
    let public = pair.public().as_str().to_owned();
    check_still_theirs(connection, member.user_id, &public).await?;
    let keys = KeyRing::new(Key::generate());
    let holders = Holders::from([(member.user_id.to_owned(), public)]);
    insert_key(connection, project_id, &keys, &holders, &Runners::new()).await?;
    note_key(connection, member, pair, &keys).await?;
    sqlx::query("UPDATE projects SET is_encryption_awaited = 0 WHERE id = $1")
        .bind(project_id)
        .execute(connection)
        .await?;
    Ok(keys)
}

/// Makes the key that a new project waits for, as only its owner can.
async fn make_awaited_key(
    connection: &mut AnyConnection,
    member: Member<'_>,
    pair: &KeyPair,
) -> Result<KeyRing, AccountError> {
    if !is_awaited(connection, member.project_id).await? {
        let message = "the project is not encrypted".to_owned();
        return Err(AccountError::Conflict(message));
    }
    let owner: String = sqlx::query_scalar("SELECT owner_id FROM projects WHERE id = $1")
        .bind(member.project_id)
        .fetch_one(&mut *connection)
        .await?;
    if owner != member.user_id || member.token_id.is_some() {
        return Err(AccountError::Closed(Obstacle::Unopened));
    }
    make_key(connection, member, pair).await
}

/// Opens the keys of a project for a member, and makes another one if somebody who has the last one has left, or if it has yet none.
async fn settle(
    connection: &mut AnyConnection,
    member: Member<'_>,
    pair: &KeyPair,
) -> Result<KeyRing, AccountError> {
    let project_id = member.project_id;
    let Some(kept) = find_kept(connection, project_id).await? else {
        return make_awaited_key(connection, member, pair).await;
    };
    let mut keys = match find_keys(connection, member, pair, &kept).await? {
        Found::Open(keys) => keys,
        Found::Renewed(keys) => {
            note_key(connection, member, pair, &keys).await?;
            keys
        }
        Found::Unaccepted(_) => return Err(AccountError::Closed(Obstacle::Unaccepted)),
        Found::Unconfirmed => return Err(AccountError::Closed(Obstacle::Unconfirmed)),
    };
    let mut holders = open_holders(&keys, &kept, project_id)?;
    let members = list_all(connection, project_id).await?;
    if !has_leaver(&holders, &members) {
        return Ok(keys);
    }
    holders.retain(|name, public| is_holder(name, public, &members));
    let runners = open_runners(&keys, &kept, project_id)?;
    let generation = to_number(keys.generation());
    let sealed = keys.renew(&label_project(project_id));
    sqlx::query(
        "UPDATE project_keys SET sealed_by_next = $1, holders = NULL, devices = NULL WHERE project_id = $2 AND generation = $3",
    )
    .bind(sealed)
    .bind(project_id)
    .bind(generation)
    .execute(&mut *connection)
    .await?;
    insert_key(connection, project_id, &keys, &holders, &runners).await?;
    for (name, public) in &holders {
        let public = PublicKey::from(public.clone());
        give_key(connection, project_id, name, &public, &keys).await?;
    }
    note_key(connection, member, pair, &keys).await?;
    Ok(keys)
}

/// Finds the keys that a member has of a project, and looks whether they are the right ones.
async fn find_keys(
    connection: &mut AnyConnection,
    member: Member<'_>,
    pair: &KeyPair,
    kept: &KeptKeys,
) -> Result<Found, AccountError> {
    let statement = match member.token_id {
        Some(_) => {
            "SELECT given_key, known_key FROM tokens WHERE project_id = $1 AND user_id = $2 AND id = $3"
        }
        None => {
            "SELECT sealed_key AS given_key, known_key FROM project_members \
             WHERE project_id = $1 AND user_id = $2 AND $3 = ''"
        }
    };
    let row = sqlx::query(statement)
        .bind(member.project_id)
        .bind(member.user_id)
        .bind(member.token_id.unwrap_or_default())
        .fetch_optional(connection)
        .await?
        .ok_or(AccountError::NotFound("project"))?;
    let generation = kept.older.len() + 1;
    let known = row
        .try_get::<Option<String>, _>("known_key")?
        .and_then(|known| open_known(member, pair, &known));
    if let Some((_, key)) = known.as_ref().filter(|(at, _)| *at == generation) {
        return Ok(Found::Open(open_ring(key.clone(), kept, member)?));
    }
    let given = row
        .try_get::<Option<String>, _>("given_key")?
        .and_then(|sealed| {
            let label = label_given(member.project_id, &member.name(), generation);
            pair.open_key(&sealed, &label).ok()
        });
    let Some(given) = given else {
        return Ok(Found::Unconfirmed);
    };
    let keys = open_ring(given, kept, member)?;
    match known {
        None => Ok(Found::Unaccepted(keys)),
        Some((at, key)) if keys.has(at, &key) => Ok(Found::Renewed(keys)),
        Some(_) => Err(wrong_key(member.project_id)),
    }
}

/// Opens the keys of a project with the last one.
fn open_ring(last: Key, kept: &KeptKeys, member: Member<'_>) -> Result<KeyRing, AccountError> {
    KeyRing::open_with(last, &kept.older, &label_project(member.project_id))
        .map_err(|_| wrong_key(member.project_id))
}

/// Reads the keys of a project, if it is encrypted.
async fn find_kept(
    connection: &mut AnyConnection,
    project_id: &str,
) -> Result<Option<KeptKeys>, AccountError> {
    let rows = sqlx::query(
        "SELECT sealed_by_next, holders, devices FROM project_keys WHERE project_id = $1 ORDER BY generation",
    )
    .bind(project_id)
    .fetch_all(connection)
    .await?;
    let Some((last, older)) = rows.split_last() else {
        return Ok(None);
    };
    let older = older.iter().map(|row| {
        let sealed: Option<String> = row.try_get("sealed_by_next")?;
        Ok(sealed.unwrap_or_default())
    });
    Ok(Some(KeptKeys {
        older: older.collect::<Result<_, sqlx::Error>>()?,
        sealed_holders: last
            .try_get::<Option<String>, _>("holders")?
            .unwrap_or_default(),
        sealed_runners: last
            .try_get::<Option<String>, _>("devices")?
            .unwrap_or_default(),
    }))
}

/// Fails if a member was given the key of a project that has none, as if somebody had deleted it to have them write in the clear.
async fn check_keyless(
    connection: &mut AnyConnection,
    member: Member<'_>,
) -> Result<(), AccountError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM project_members WHERE project_id = $1 AND user_id = $2 \
         AND (known_key IS NOT NULL OR sealed_key IS NOT NULL)) \
         + (SELECT COUNT(*) FROM tokens WHERE id = $3 AND (known_key IS NOT NULL OR given_key IS NOT NULL))",
    )
    .bind(member.project_id)
    .bind(member.user_id)
    .bind(member.token_id)
    .fetch_one(connection)
    .await?;
    if count == 0 {
        Ok(())
    } else {
        Err(wrong_key(member.project_id))
    }
}

/// Fails if a user has deleted their passphrase since their keys were opened, as nobody could open what is encrypted for these.
async fn check_still_theirs(
    connection: &mut AnyConnection,
    user_id: &str,
    public_key: &str,
) -> Result<(), AccountError> {
    let found = sqlx::query("SELECT 1 FROM user_keys WHERE user_id = $1 AND public_key = $2")
        .bind(user_id)
        .bind(public_key)
        .fetch_optional(connection)
        .await?;
    match found {
        Some(_) => Ok(()),
        None => Err(AccountError::Closed(Obstacle::NoPassphrase)),
    }
}

/// Opens the list of those who were given the last key of a project.
fn open_holders(
    keys: &KeyRing,
    kept: &KeptKeys,
    project_id: &str,
) -> Result<Holders, AccountError> {
    let list = keys
        .last()
        .open(&kept.sealed_holders, &label_holders(project_id))
        .map_err(|_| wrong_key(project_id))?;
    serde_json::from_slice(&list).map_err(|_| wrong_key(project_id))
}

/// Opens the list of the runners that the members of a project know.
fn open_runners(
    keys: &KeyRing,
    kept: &KeptKeys,
    project_id: &str,
) -> Result<Runners, AccountError> {
    let broken = || AccountError::Broken(format!("the runners that project {project_id} knows"));
    let list = keys.last();
    let list = list.open(&kept.sealed_runners, &label_runners(project_id));
    serde_json::from_slice(&list.map_err(|_| broken())?).map_err(|_| broken())
}

/// Refuses keys that are not the ones that a project has now.
fn check_generation(keys: &KeyRing, kept: &KeptKeys) -> Result<(), AccountError> {
    if kept.older.len() + 1 == keys.generation() {
        Ok(())
    } else {
        Err(changed_meanwhile())
    }
}

/// Writes the list of those who were given the last key of a project.
async fn write_holders(
    connection: &mut AnyConnection,
    project_id: &str,
    keys: &KeyRing,
    holders: &Holders,
) -> Result<(), AccountError> {
    sqlx::query("UPDATE project_keys SET holders = $1 WHERE project_id = $2 AND generation = $3")
        .bind(seal_holders(project_id, keys, holders))
        .bind(project_id)
        .bind(to_number(keys.generation()))
        .execute(connection)
        .await?;
    Ok(())
}

/// Stores that a project has got another key, which is the last of a ring.
async fn insert_key(
    connection: &mut AnyConnection,
    project_id: &str,
    keys: &KeyRing,
    holders: &Holders,
    runners: &Runners,
) -> Result<(), AccountError> {
    sqlx::query(
        "INSERT INTO project_keys (project_id, generation, holders, created_at, devices) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(project_id)
    .bind(to_number(keys.generation()))
    .bind(seal_holders(project_id, keys, holders))
    .bind(to_millis(Utc::now()))
    .bind(seal_runners(project_id, keys, runners))
    .execute(connection)
    .await?;
    Ok(())
}

/// Encrypts the last key of a project for a member or a token of the name, who takes it when they come.
async fn give_key(
    connection: &mut AnyConnection,
    project_id: &str,
    name: &str,
    public: &PublicKey,
    keys: &KeyRing,
) -> Result<(), AccountError> {
    let label = label_given(project_id, name, keys.generation());
    let sealed = public
        .seal_key(keys.last(), &label)
        .map_err(|_| AccountError::Conflict("their key is none".to_owned()))?;
    let (statement, id) = match name.strip_prefix(TOKEN) {
        Some(id) => (
            "UPDATE tokens SET given_key = $1 WHERE project_id = $2 AND id = $3",
            id,
        ),
        None => (
            "UPDATE project_members SET sealed_key = $1 WHERE project_id = $2 AND user_id = $3",
            name,
        ),
    };
    sqlx::query(statement)
        .bind(sealed)
        .bind(project_id)
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

/// Notes the last key of a project as the one that a member or their token knows to be right.
async fn note_key(
    connection: &mut AnyConnection,
    member: Member<'_>,
    pair: &KeyPair,
    keys: &KeyRing,
) -> Result<(), AccountError> {
    let generation = keys.generation();
    let sealed = derive_known(pair).seal_key(keys.last(), &label_known(member, generation));
    let (statement, id) = match member.token_id {
        Some(id) => (
            "UPDATE tokens SET known_key = $1, given_key = NULL WHERE project_id = $2 AND id = $3",
            id,
        ),
        None => (
            "UPDATE project_members SET known_key = $1, sealed_key = NULL WHERE project_id = $2 AND user_id = $3",
            member.user_id,
        ),
    };
    sqlx::query(statement)
        .bind(format!("{generation}.{sealed}"))
        .bind(member.project_id)
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

/// Opens the key of a project that a member has noted, with its generation. One from before they set another passphrase is none.
fn open_known(member: Member<'_>, pair: &KeyPair, known: &str) -> Option<(usize, Key)> {
    let (generation, sealed) = known.split_once('.')?;
    let generation = generation.parse().ok()?;
    let key = derive_known(pair).open_key(sealed, &label_known(member, generation));
    Some((generation, key.ok()?))
}

/// Lists the members of a project, with the public key of each who has one.
async fn list_members(
    connection: &mut AnyConnection,
    project_id: &str,
) -> Result<Members, AccountError> {
    let rows = sqlx::query(
        "SELECT project_members.user_id, public_key, \
         CASE WHEN sealed_key IS NULL AND known_key IS NULL THEN 0 ELSE 1 END AS is_given FROM project_members \
         LEFT JOIN user_keys ON user_keys.user_id = project_members.user_id WHERE project_id = $1",
    )
    .bind(project_id)
    .fetch_all(connection)
    .await?;
    let members = rows.iter().map(|row| {
        let keys = MemberKeys {
            public: row.try_get("public_key")?,
            is_given: row.try_get::<i64, _>("is_given")? != 0,
        };
        Ok((row.try_get("user_id")?, keys))
    });
    Ok(members.collect::<Result<_, sqlx::Error>>()?)
}

/// Lists the members of a project and the tokens for it that have not ended, which is who may have its key.
async fn list_all(
    connection: &mut AnyConnection,
    project_id: &str,
) -> Result<Members, AccountError> {
    let mut all = list_members(connection, project_id).await?;
    let rows = sqlx::query(
        "SELECT id, public_key, CASE WHEN given_key IS NULL AND known_key IS NULL THEN 0 ELSE 1 END AS is_given \
         FROM tokens WHERE project_id = $1 AND expires_at > $2",
    )
    .bind(project_id)
    .bind(to_millis(Utc::now()))
    .fetch_all(connection)
    .await?;
    for row in &rows {
        let keys = MemberKeys {
            public: row.try_get("public_key")?,
            is_given: row.try_get::<i64, _>("is_given")? != 0,
        };
        all.insert(name_token(row.try_get("id")?), keys);
    }
    Ok(all)
}

/// Lists the members who were not given the last key of a project, by email.
async fn list_waiting(
    connection: &mut AnyConnection,
    project_id: &str,
    keys: &KeyRing,
) -> Result<Vec<WaitingMember>, AccountError> {
    let kept = find_kept(connection, project_id).await?;
    let kept = kept
        .filter(|kept| kept.older.len() + 1 == keys.generation())
        .ok_or_else(changed_meanwhile)?;
    let holders = open_holders(keys, &kept, project_id)?;
    let rows = sqlx::query(
        "SELECT users.id, email, public_key FROM project_members JOIN users ON users.id = project_members.user_id \
         LEFT JOIN user_keys ON user_keys.user_id = users.id WHERE project_id = $1 ORDER BY email",
    )
    .bind(project_id)
    .fetch_all(connection)
    .await?;
    let mut waiting = Vec::new();
    for row in &rows {
        let user_id: String = row.try_get("id")?;
        let public: Option<String> = row.try_get("public_key")?;
        if public.is_some() && holders.get(&user_id) == public.as_ref() {
            continue;
        }
        waiting.push(WaitingMember {
            user_id,
            email: row.try_get("email")?,
            code: public.map(|public| PublicKey::from(public).write_code()),
        });
    }
    Ok(waiting)
}

/// Fails unless a user is a member of a project.
async fn check_member(
    connection: &mut AnyConnection,
    member: Member<'_>,
) -> Result<(), AccountError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM project_members WHERE project_id = $1 AND user_id = $2",
    )
    .bind(member.project_id)
    .bind(member.user_id)
    .fetch_one(connection)
    .await?;
    if count == 0 {
        return Err(AccountError::NotFound("project"));
    }
    Ok(())
}

/// Finds why the keys of a member are not open in their browser, or those of their token.
async fn find_closed(
    connection: &mut AnyConnection,
    member: Member<'_>,
) -> Result<Obstacle, AccountError> {
    if member.token_id.is_some() {
        return Ok(Obstacle::Program);
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_keys WHERE user_id = $1")
        .bind(member.user_id)
        .fetch_one(connection)
        .await?;
    Ok(if count == 0 {
        Obstacle::NoPassphrase
    } else {
        Obstacle::Locked
    })
}

/// Whether somebody has the key of a project who is no member any more, has come back since, or has other keys of their own now, or
/// whether a token has it that has ended.
fn has_leaver(holders: &Holders, members: &Members) -> bool {
    !holders
        .iter()
        .all(|(name, public)| is_holder(name, public, members))
}

/// Whether somebody who was given a key has been a member since, and still has the key that it was encrypted for.
fn is_holder(name: &str, public: &str, members: &Members) -> bool {
    members
        .get(name)
        .is_some_and(|keys| keys.is_given && keys.public.as_deref() == Some(public))
}

fn name_token(id: &str) -> String {
    format!("{TOKEN}{id}")
}

/// Whether two codes are the same, however one is typed.
fn is_same_code(code: &str, typed: &str) -> bool {
    let read = |text: &str| -> String {
        let letters = text.chars().filter(char::is_ascii_alphanumeric);
        letters.collect::<String>().to_ascii_lowercase()
    };
    read(code) == read(typed)
}

fn seal_holders(project_id: &str, keys: &KeyRing, holders: &Holders) -> String {
    let list = serde_json::to_vec(holders).expect("a list of texts is plain data");
    keys.last().seal(&list, &label_holders(project_id))
}

fn seal_runners(project_id: &str, keys: &KeyRing, runners: &Runners) -> String {
    let list = serde_json::to_vec(runners).expect("a list of texts is plain data");
    keys.last().seal(&list, &label_runners(project_id))
}

/// The key that a member notes the keys of their projects with.
fn derive_known(pair: &KeyPair) -> Key {
    pair.derive("the keys of projects that a user knows")
}

fn label_project(id: &str) -> String {
    format!("project {id}")
}

fn label_holders(project_id: &str) -> String {
    format!("who has the key of project {project_id}")
}

fn label_runners(project_id: &str) -> String {
    format!("the runners that project {project_id} knows")
}

fn label_given(project_id: &str, name: &str, generation: usize) -> String {
    format!("key {generation} of project {project_id} for user {name}")
}

fn label_known(member: Member<'_>, generation: usize) -> String {
    let (project_id, name) = (member.project_id, member.name());
    format!("key {generation} of project {project_id} as user {name} knows it")
}

fn to_number(generation: usize) -> i64 {
    i64::try_from(generation).expect("no project has so many keys")
}

fn changed_meanwhile() -> AccountError {
    AccountError::Conflict("who is in the project has changed meanwhile: try again".to_owned())
}

/// What a key means that does not follow the one that a member knows, which nobody but an intruder gives them.
fn wrong_key(project_id: &str) -> AccountError {
    AccountError::Broken(format!("the key of project {project_id}"))
}
