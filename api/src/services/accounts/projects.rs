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

//! Projects, which have time on the devices.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use sqlx::any::AnyRow;
use sqlx::{Any, Executor, Row, Transaction};
use uuid::Uuid;

use crate::libs::db::Db;
use crate::libs::db::time::{from_millis, to_millis};
use crate::services::accounts::calibrators::{Cancellation, insert_cancellation};
use crate::services::accounts::error::AccountError;
use crate::services::accounts::project_keys::check_may_leave;
use crate::services::accounts::users::{User, read_user};

const MICROSECONDS: f64 = 1e6;
const FOR_OWNER: &str = "only the owner of the project may do that";

/// Begins what reads projects with [`read_project`].
const SELECT: &str = "SELECT projects.*, (SELECT COUNT(*) FROM project_members WHERE project_id = projects.id) \
    AS member_count, (SELECT COUNT(*) FROM project_keys WHERE project_id = projects.id) AS key_count, \
    (SELECT COUNT(*) FROM clear_copies WHERE project_id = projects.id) AS copy_count FROM projects";

/// A group of users with time on the devices.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The user who may change it, and its members.
    pub owner_id: String,
    /// Whether it is the one that a user has to themselves.
    pub is_personal: bool,
    /// Whether it may run jobs.
    pub is_active: bool,
    /// Whether its jobs may have pulses of their own.
    pub is_pulse_allowed: bool,
    /// Whether only its members can open what is in it.
    pub is_encrypted: bool,
    /// Whether jobs from before it was encrypted are still stored in the clear somewhere.
    pub has_clear_copies: bool,
    /// The time left on the devices, which its last job may have made negative.
    pub qpu_seconds: f64,
    /// What it may keep as files beyond the limit that each project has.
    pub extra_file_bytes: i64,
    pub member_count: i64,
    pub created_at: DateTime<Utc>,
}

/// What is changed of a project. What is `None` stays.
#[derive(Debug, Clone, Default)]
pub struct ProjectChange {
    pub name: Option<String>,
    pub description: Option<String>,
    /// The user who becomes the owner, and a member if they are none and the owner chooses them.
    pub owner_id: Option<String>,
    pub is_active: Option<bool>,
    pub is_pulse_allowed: Option<bool>,
    /// The time added to what is left, or taken from it.
    pub added_qpu_seconds: Option<f64>,
    /// The storage added for its files, or taken from it.
    pub added_file_bytes: Option<i64>,
}

/// The projects that a database holds.
#[derive(Debug, Clone)]
pub struct Projects {
    db: Db,
}

impl Projects {
    /// The projects in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// Creates a project with one member, its owner.
    ///
    /// # Errors
    ///
    /// Fails if another project has the name, or if there is no such user.
    pub async fn create(
        &self,
        name: &str,
        description: &str,
        owner_id: &str,
        qpu_seconds: f64,
    ) -> Result<Project, AccountError> {
        self.insert(name, description, owner_id, qpu_seconds, false)
            .await
    }

    /// Has a new project be encrypted before anything is stored in it, once its owner opens it.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn await_encryption(&self, id: &str) -> Result<Project, AccountError> {
        let mut transaction = self.db.begin().await?;
        await_encryption(&mut transaction, id).await?;
        transaction.commit().await?;
        self.get(id).await
    }

    /// Gives a user the project that is theirs alone, if they have none yet.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn ensure_personal(&self, user: &User, qpu_seconds: f64) -> Result<(), AccountError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM projects WHERE owner_id = $1 AND is_personal = 1",
        )
        .bind(&user.id)
        .fetch_one(self.db.pool())
        .await?;
        if count > 0 {
            return Ok(());
        }
        match self
            .insert(&user.email, "", &user.id, qpu_seconds, true)
            .await
        {
            // Another login of theirs was faster.
            Ok(_) | Err(AccountError::Conflict(_)) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Gets the project that is a user's alone.
    ///
    /// # Errors
    ///
    /// Fails if they have none yet.
    pub async fn get_personal(&self, user: &User) -> Result<Project, AccountError> {
        let personal = format!("{SELECT} WHERE owner_id = $1 AND is_personal = 1");
        let row = sqlx::query(sqlx::AssertSqlSafe(personal))
            .bind(&user.id)
            .fetch_optional(self.db.pool())
            .await?;
        Ok(read_project(
            &row.ok_or(AccountError::NotFound("project"))?,
        )?)
    }

    /// Gets a project by id.
    ///
    /// # Errors
    ///
    /// Fails if there is none.
    pub async fn get(&self, id: &str) -> Result<Project, AccountError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!("{SELECT} WHERE id = $1")))
            .bind(id)
            .fetch_optional(self.db.pool())
            .await?;
        Ok(read_project(
            &row.ok_or(AccountError::NotFound("project"))?,
        )?)
    }

    /// Gets a project that a user may see: their own, those they are a member of, and all for an administrator.
    ///
    /// # Errors
    ///
    /// Fails if there is none, and in the same way if they may not see it.
    pub async fn get_for(&self, user: &User, id: &str) -> Result<Project, AccountError> {
        if !user.is_admin && !self.is_member(id, &user.id).await? {
            return Err(AccountError::NotFound("project"));
        }
        self.get(id).await
    }

    /// Gets the name of a project that anyone who has its id may ask to join: an active one that is no user's alone.
    ///
    /// # Errors
    ///
    /// Fails in the same way if there is none, if it is closed, and if it is a user's alone, whose name is their email.
    pub async fn get_name(&self, id: &str) -> Result<String, AccountError> {
        let statement =
            "SELECT name FROM projects WHERE id = $1 AND is_active = 1 AND is_personal = 0";
        sqlx::query_scalar(statement)
            .bind(id)
            .fetch_optional(self.db.pool())
            .await?
            .ok_or(AccountError::NotFound("project"))
    }

    /// Gets a project that a user may delete: the owner, or an administrator.
    ///
    /// # Errors
    ///
    /// Fails if there is none that they may see, and refuses a member who is not its owner.
    pub async fn get_to_delete(&self, user: &User, id: &str) -> Result<Project, AccountError> {
        if user.is_admin {
            self.get(id).await
        } else {
            self.get_owned(user, id).await
        }
    }

    /// Gets a project that a user is the owner of.
    ///
    /// # Errors
    ///
    /// Fails if there is none that they may see, and refuses whoever is not its owner, an administrator too.
    pub async fn get_owned(&self, user: &User, id: &str) -> Result<Project, AccountError> {
        let project = self.get_for(user, id).await?;
        if project.owner_id != user.id {
            return Err(AccountError::Refused(FOR_OWNER.to_owned()));
        }
        Ok(project)
    }

    /// Gets a project that a user may run jobs for: an active one, with time left, that they are a member of.
    ///
    /// # Errors
    ///
    /// Fails if they are no member of such a project or are shut out, and refuses one without time.
    pub async fn get_to_run(&self, user_id: &str, id: &str) -> Result<Project, AccountError> {
        let of_member = format!(
            "{SELECT} JOIN project_members ON project_id = projects.id JOIN users ON users.id = user_id \
             WHERE projects.id = $1 AND user_id = $2 AND users.is_active = 1"
        );
        let row = sqlx::query(sqlx::AssertSqlSafe(of_member))
            .bind(id)
            .bind(user_id)
            .fetch_optional(self.db.pool())
            .await?;
        let project = read_project(&row.ok_or(AccountError::NotFound("project"))?)?;
        if !project.is_active {
            return Err(AccountError::Refused(
                "the project is not active".to_owned(),
            ));
        }
        if project.qpu_seconds <= 0.0 {
            return Err(AccountError::Refused(
                "the project has no time left on the devices".to_owned(),
            ));
        }
        Ok(project)
    }

    /// Whether a user may run jobs for any project.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn has_time(&self, user: &User) -> Result<bool, AccountError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM projects JOIN project_members ON project_id = projects.id \
             WHERE user_id = $1 AND is_active = 1 AND qpu_us > 0",
        )
        .bind(&user.id)
        .fetch_one(self.db.pool())
        .await?;
        Ok(count > 0)
    }

    /// Finds the projects whose time has become low, or has run out, since this was last asked.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_running_out(&self, low_seconds: f64) -> Result<Vec<Project>, AccountError> {
        const LEVEL: &str = "CASE WHEN qpu_us <= 0 THEN 2 WHEN qpu_us <= $1 THEN 1 ELSE 0 END";
        let low = to_microseconds(low_seconds);
        let changed = format!("{SELECT} WHERE time_level <> {LEVEL}");
        let rows = sqlx::query(sqlx::AssertSqlSafe(changed))
            .bind(low)
            .fetch_all(self.db.pool())
            .await?;
        let update =
            format!("UPDATE projects SET time_level = {LEVEL} WHERE id = $2 RETURNING time_level");
        let mut found = Vec::new();
        for row in &rows {
            let project = read_project(row)?;
            let level: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(update.clone()))
                .bind(low)
                .bind(&project.id)
                .fetch_optional(self.db.pool())
                .await?;
            if level > Some(row.try_get("time_level")?) {
                found.push(project);
            }
        }
        Ok(found)
    }

    /// Takes the time that a job ran from what its project has left, in the transaction that notes the job.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn charge(
        transaction: &mut Transaction<'static, Any>,
        id: &str,
        seconds: f64,
    ) -> Result<(), AccountError> {
        sqlx::query("UPDATE projects SET qpu_us = qpu_us - $1 WHERE id = $2")
            .bind(to_microseconds(seconds))
            .bind(id)
            .execute(&mut **transaction)
            .await?;
        Ok(())
    }

    /// Lists the projects of a member, or all for `None`, by name.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list(
        &self,
        member_id: Option<&str>,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<Project>, AccountError> {
        let of_member = format!(
            "{SELECT} WHERE $1 = '' OR id IN (SELECT project_id FROM project_members WHERE user_id = $1) \
             ORDER BY LOWER(name), id LIMIT $2 OFFSET $3"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(of_member))
            .bind(member_id.unwrap_or_default())
            .bind(limit)
            .bind(skip)
            .fetch_all(self.db.pool())
            .await?;
        Ok(rows.iter().map(read_project).collect::<Result<_, _>>()?)
    }

    /// Changes a project for a user. Only its owner renames and transfers it, but an administrator makes another of its members
    /// the owner if the one it has is disabled. That the rest is for administrators is for the caller to check.
    ///
    /// # Errors
    ///
    /// Fails if there is no such project or new owner that they may see, refuses what they may not change, and fails if another
    /// project has the new name, or if a personal project would get another name or owner.
    pub async fn change(
        &self,
        user: &User,
        id: &str,
        change: &ProjectChange,
    ) -> Result<Project, AccountError> {
        let project = self.get_for(user, id).await?;
        let is_new = |new: &Option<String>, old: &str| new.as_ref().is_some_and(|new| new != old);
        let is_renamed = is_new(&change.name, &project.name);
        let is_described = is_new(&change.description, &project.description);
        let owner_id = change.owner_id.as_ref();
        let new_owner_id = owner_id.filter(|new| **new != project.owner_id);
        if (is_renamed || is_described || !user.is_admin) && project.owner_id != user.id {
            return Err(AccountError::Refused(FOR_OWNER.to_owned()));
        }
        if project.is_personal && (is_renamed || new_owner_id.is_some()) {
            return Err(AccountError::Conflict(
                "a personal project keeps its name and its owner".to_owned(),
            ));
        }
        let mut transaction = self.db.begin().await?;
        if let Some(owner_id) = new_owner_id {
            check_may_transfer(&mut transaction, user, id, owner_id).await?;
            check_may_own(&mut transaction, owner_id).await?;
            insert_member(&mut *transaction, id, owner_id).await?;
        }
        sqlx::query(
            "UPDATE projects SET name = COALESCE($1, name), description = COALESCE($2, description), \
             owner_id = COALESCE($3, owner_id), is_active = COALESCE($4, is_active), \
             is_pulse_allowed = COALESCE($5, is_pulse_allowed), qpu_us = qpu_us + $6, \
             extra_file_bytes = extra_file_bytes + $7 WHERE id = $8",
        )
        .bind(change.name.as_deref())
        .bind(change.description.as_deref())
        .bind(new_owner_id)
        .bind(change.is_active.map(i64::from))
        .bind(change.is_pulse_allowed.map(i64::from))
        .bind(to_microseconds(change.added_qpu_seconds.unwrap_or_default()))
        .bind(change.added_file_bytes.unwrap_or_default())
        .bind(id)
        .execute(&mut *transaction)
        .await
        .map_err(name_conflict)?;
        transaction.commit().await?;
        self.get(id).await
    }

    /// Deletes a project, with its tokens, and notes that each device is to cancel its bookings.
    ///
    /// # Errors
    ///
    /// Fails if there is none, or if it is a personal one, which goes with its user.
    pub async fn delete(&self, id: &str) -> Result<(), AccountError> {
        if self.get(id).await?.is_personal {
            return Err(AccountError::Conflict(
                "a personal project goes with its user".to_owned(),
            ));
        }
        let mut transaction = self.db.begin().await?;
        sqlx::query("DELETE FROM projects WHERE id = $1")
            .bind(id)
            .execute(&mut *transaction)
            .await?;
        let bookings = Cancellation::Project(id.to_owned());
        insert_cancellation(&mut transaction, &bookings, None).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Lists the members of a project, by email.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_members(&self, id: &str) -> Result<Vec<User>, AccountError> {
        let rows = sqlx::query(
            "SELECT users.* FROM project_members JOIN users ON users.id = project_members.user_id \
             WHERE project_id = $1 ORDER BY email",
        )
        .bind(id)
        .fetch_all(self.db.pool())
        .await?;
        Ok(rows.iter().map(read_user).collect::<Result<_, _>>()?)
    }

    /// Lists the ids of the projects that a user is a member of.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_ids(&self, user_id: &str) -> Result<HashSet<String>, AccountError> {
        let ids = sqlx::query_scalar("SELECT project_id FROM project_members WHERE user_id = $1");
        let ids: Vec<String> = ids.bind(user_id).fetch_all(self.db.pool()).await?;
        Ok(ids.into_iter().collect())
    }

    /// Whether a user is a member of a project.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn is_member(&self, id: &str, user_id: &str) -> Result<bool, AccountError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM project_members WHERE project_id = $1 AND user_id = $2",
        )
        .bind(id)
        .bind(user_id)
        .fetch_one(self.db.pool())
        .await?;
        Ok(count > 0)
    }

    /// Makes a user a member of a project, if they are none.
    ///
    /// # Errors
    ///
    /// Fails if there is no such user or project, or if the project is personal, as it goes with its user.
    pub async fn add_member(&self, id: &str, user_id: &str) -> Result<(), AccountError> {
        if self.get(id).await?.is_personal {
            return Err(AccountError::Conflict(
                "a personal project has no other members".to_owned(),
            ));
        }
        insert_member(self.db.pool(), id, user_id).await
    }

    /// Takes a member out of a project, with their tokens for it.
    ///
    /// # Errors
    ///
    /// Fails if they are its owner, or the last one who can open it.
    pub async fn remove_member(&self, id: &str, user_id: &str) -> Result<(), AccountError> {
        let mut transaction = self.db.begin().await?;
        if lock_owner(&mut transaction, id).await? == user_id {
            return Err(AccountError::Conflict(
                "the owner of a project is a member of it".to_owned(),
            ));
        }
        check_may_leave(&mut transaction, id, user_id).await?;
        for statement in [
            "DELETE FROM tokens WHERE project_id = $1 AND user_id = $2",
            "DELETE FROM project_members WHERE project_id = $1 AND user_id = $2",
        ] {
            sqlx::query(statement)
                .bind(id)
                .bind(user_id)
                .execute(&mut *transaction)
                .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Creates a project in a transaction of its own.
    async fn insert(
        &self,
        name: &str,
        description: &str,
        owner_id: &str,
        qpu_seconds: f64,
        is_personal: bool,
    ) -> Result<Project, AccountError> {
        let mut transaction = self.db.begin().await?;
        let id = insert_project(
            &mut transaction,
            name,
            description,
            owner_id,
            qpu_seconds,
            is_personal,
        )
        .await?;
        transaction.commit().await?;
        self.get(&id).await
    }
}

/// Makes a project with one member, its owner, and gives its id.
pub(crate) async fn insert_project(
    transaction: &mut Transaction<'static, Any>,
    name: &str,
    description: &str,
    owner_id: &str,
    qpu_seconds: f64,
    is_personal: bool,
) -> Result<String, AccountError> {
    check_may_own(transaction, owner_id).await?;
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO projects \
         (id, name, description, owner_id, is_personal, is_active, is_pulse_allowed, qpu_us, time_level, \
          pseudonym, created_at) \
         VALUES ($1, $2, $3, $4, $5, 1, 0, $6, CASE WHEN $6 <= 0 THEN 2 ELSE 1 END, $7, $8)",
    )
    .bind(&id)
    .bind(name)
    .bind(description)
    .bind(owner_id)
    .bind(i64::from(is_personal))
    .bind(to_microseconds(qpu_seconds))
    .bind(Uuid::new_v4().to_string())
    .bind(to_millis(Utc::now()))
    .execute(&mut **transaction)
    .await
    .map_err(name_conflict)?;
    insert_member(&mut **transaction, &id, owner_id).await?;
    Ok(id)
}

/// Has a new project be encrypted before anything is stored in it.
pub(crate) async fn await_encryption(
    transaction: &mut Transaction<'static, Any>,
    id: &str,
) -> Result<(), AccountError> {
    sqlx::query("UPDATE projects SET is_encryption_awaited = 1 WHERE id = $1")
        .bind(id)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Refuses a new owner whom a user may not choose: an administrator only gives a project whose owner is disabled to a member.
async fn check_may_transfer(
    transaction: &mut Transaction<'static, Any>,
    user: &User,
    project_id: &str,
    new_owner_id: &str,
) -> Result<(), AccountError> {
    let owner_id = lock_owner(transaction, project_id).await?;
    if owner_id == user.id {
        return Ok(());
    }
    if !user.is_admin || is_active_member(transaction, project_id, &owner_id).await? {
        return Err(AccountError::Refused(
            "only the owner of the project may transfer it, unless they are disabled".to_owned(),
        ));
    }
    if !is_active_member(transaction, project_id, new_owner_id).await? {
        return Err(AccountError::Conflict(
            "the new owner has to be a member of the project who is not disabled".to_owned(),
        ));
    }
    Ok(())
}

/// Gets the owner of a project, who stays the same until the transaction has ended.
async fn lock_owner(
    transaction: &mut Transaction<'static, Any>,
    project_id: &str,
) -> Result<String, AccountError> {
    // Whoever transfers it, or leaves it, changes this row too, and waits.
    sqlx::query_scalar("UPDATE projects SET owner_id = owner_id WHERE id = $1 RETURNING owner_id")
        .bind(project_id)
        .fetch_optional(&mut **transaction)
        .await?
        .ok_or(AccountError::NotFound("project"))
}

/// Whether a user is a member of a project, and not disabled.
async fn is_active_member(
    transaction: &mut Transaction<'static, Any>,
    project_id: &str,
    user_id: &str,
) -> Result<bool, AccountError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM project_members JOIN users ON users.id = user_id \
         WHERE project_id = $1 AND user_id = $2 AND is_active = 1",
    )
    .bind(project_id)
    .bind(user_id)
    .fetch_one(&mut **transaction)
    .await?;
    Ok(count > 0)
}

/// Refuses to give a project to a user who is being forgotten, as it would keep them from being so.
async fn check_may_own(
    transaction: &mut Transaction<'static, Any>,
    user_id: &str,
) -> Result<(), AccountError> {
    // Whoever begins to forget them changes this row too, and waits.
    sqlx::query("UPDATE users SET is_active = is_active WHERE id = $1")
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM erasures WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&mut **transaction)
        .await?;
    if count == 0 {
        return Ok(());
    }
    Err(AccountError::Conflict(
        "the user is being deleted".to_owned(),
    ))
}

/// Makes a user a member of a project, if they are none.
pub(crate) async fn insert_member(
    executor: impl Executor<'_, Database = Any>,
    id: &str,
    user_id: &str,
) -> Result<(), AccountError> {
    sqlx::query(
        "INSERT INTO project_members (project_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(user_id)
    .execute(executor)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .is_some_and(|error| error.is_foreign_key_violation())
        {
            AccountError::NotFound("user or project")
        } else {
            error.into()
        }
    })?;
    Ok(())
}

/// A project from its row.
fn read_project(row: &AnyRow) -> Result<Project, sqlx::Error> {
    Ok(Project {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        owner_id: row.try_get("owner_id")?,
        is_personal: row.try_get::<i64, _>("is_personal")? != 0,
        is_active: row.try_get::<i64, _>("is_active")? != 0,
        is_pulse_allowed: row.try_get::<i64, _>("is_pulse_allowed")? != 0,
        is_encrypted: row.try_get::<i64, _>("key_count")? != 0
            || row.try_get::<i64, _>("is_encryption_awaited")? != 0,
        has_clear_copies: row.try_get::<i64, _>("copy_count")? != 0,
        qpu_seconds: to_seconds(row.try_get("qpu_us")?),
        extra_file_bytes: row.try_get("extra_file_bytes")?,
        member_count: row.try_get("member_count")?,
        created_at: from_millis(row.try_get("created_at")?),
    })
}

/// Whole microseconds. More than 290 thousand years become that many.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a number that is too large becomes the largest"
)]
pub(crate) fn to_microseconds(seconds: f64) -> i64 {
    (seconds * MICROSECONDS).round() as i64
}

/// Seconds, as the API has them.
#[expect(
    clippy::cast_precision_loss,
    reason = "no project has so much time that a microsecond is lost"
)]
pub(crate) fn to_seconds(microseconds: i64) -> f64 {
    microseconds as f64 / MICROSECONDS
}

/// What a refused name means to the one who chose it.
fn name_conflict(error: sqlx::Error) -> AccountError {
    let kind = error.as_database_error();
    if kind.is_some_and(|error| error.is_unique_violation()) {
        AccountError::Conflict("another project has that name".to_owned())
    } else if kind.is_some_and(|error| error.is_foreign_key_violation()) {
        AccountError::NotFound("user")
    } else {
        error.into()
    }
}
