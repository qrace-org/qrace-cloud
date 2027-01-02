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

//! What people change in files that several may write at once.

use chrono::{DateTime, Utc};
use sqlx::any::AnyRow;
use sqlx::{AnyConnection, Row};

use super::error::FileError;
use super::file::{File, OpenFile};
use super::store::{Files, check_content, check_room, count_length, find_file, unify_line_ends};
use super::text_change::TextChange;
use crate::libs::db::time::to_millis;

/// How many changes may come at once.
const MAX_CHANGES: usize = 200;
/// How long a file may be between two changes that come together, in bytes.
const MAX_PASSING_BYTES: usize = 2 << 20;
/// How many of the last changes to the files of a project are kept, and how many letters they may have together.
const MAX_KEPT: i64 = 2000;
const MAX_KEPT_LETTERS: i64 = 1 << 20;
/// How many of the pages that changed a file are remembered.
const MAX_CLIENTS: i64 = 1000;

/// Changes that one made to a file, one after the other.
#[derive(Debug)]
pub struct NewChanges<'a> {
    pub user_id: &'a str,
    /// The open page that they were made in, by which it finds its own among those of others.
    pub client_id: &'a str,
    /// That of the file which they were made to.
    pub revision: i64,
    pub changes: &'a [TextChange],
}

/// A change to a file, as those who write in it too are told of it.
#[derive(Debug, Clone)]
pub struct Change {
    pub client_id: String,
    pub change: TextChange,
}

impl Files {
    /// Makes changes to a file, unless the files of its project would have more than `max_bytes` after them.
    ///
    /// # Errors
    ///
    /// Fails if the file has changed since, if a change does not fit it, or if the project has no room.
    pub async fn change(
        &self,
        project_id: &str,
        id: &str,
        new: &NewChanges<'_>,
        max_bytes: i64,
    ) -> Result<File, FileError> {
        if new.changes.len() > MAX_CHANGES {
            return Err(FileError::Invalid(format!(
                "at most {MAX_CHANGES} changes may come at once"
            )));
        }
        let mut transaction = self.begin_change(project_id).await?;
        let before = find_file(&mut transaction, project_id, id).await?;
        check_revision(&before.file, new.revision)?;
        let mut content = before.content;
        for change in new.changes {
            content = change.apply(&content)?;
            // A later change may make it shorter again, but not before it takes the cloud long.
            if content.len() > MAX_PASSING_BYTES {
                check_content(&content)?;
            }
        }
        check_content(&content)?;
        let added_bytes = count_length(&content) - before.file.bytes;
        check_room(&mut transaction, project_id, added_bytes, max_bytes).await?;
        write_content(&mut transaction, id, &content, new).await?;
        keep_changes(&mut transaction, &before.file, new).await?;
        note_client(&mut transaction, id, new).await?;
        forget_old_changes(&mut transaction, project_id).await?;
        let after = find_file(&mut transaction, project_id, id).await?;
        transaction.commit().await?;
        Ok(after.file)
    }

    /// Puts something else in a file, whatever is there.
    ///
    /// # Errors
    ///
    /// Fails if the project has no such file or no room, or if the content is none of a file.
    pub async fn replace(
        &self,
        project_id: &str,
        id: &str,
        user_id: &str,
        content: &str,
        max_bytes: i64,
    ) -> Result<File, FileError> {
        let before = self.get(project_id, id).await?;
        let content = unify_line_ends(content);
        if before.content == content {
            return Ok(before.file);
        }
        let new = NewChanges {
            user_id,
            client_id: "",
            revision: before.file.revision,
            changes: &[TextChange::between(&before.content, &content)],
        };
        self.change(project_id, id, &new, max_bytes).await
    }

    /// Lists the changes to a file since a revision, the oldest first, with those of all who write in it.
    ///
    /// # Errors
    ///
    /// Fails if the project has no such file, or if the changes are too old to be kept.
    pub async fn list_changes(
        &self,
        project_id: &str,
        id: &str,
        since: i64,
    ) -> Result<Vec<Change>, FileError> {
        let OpenFile { file, .. } = self.get(project_id, id).await?;
        let rows = sqlx::query(
            "SELECT client_id, change FROM file_changes WHERE file_id = $1 AND revision > $2 AND revision <= $3 \
             ORDER BY revision",
        )
        .bind(id)
        .bind(since)
        .bind(file.revision)
        .fetch_all(self.db().pool())
        .await?;
        if i64::try_from(rows.len()).ok() != file.revision.checked_sub(since) {
            return Err(FileError::Gone);
        }
        rows.iter().map(read_change).collect()
    }

    /// Finds the revision of a file after the last change that an open page made to it, unless that is long ago.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn find_client_revision(
        &self,
        file_id: &str,
        client_id: &str,
    ) -> Result<Option<i64>, FileError> {
        let statement = "SELECT revision FROM file_clients WHERE file_id = $1 AND client_id = $2";
        Ok(sqlx::query_scalar(statement)
            .bind(file_id)
            .bind(client_id)
            .fetch_optional(self.db().pool())
            .await?)
    }

    /// Forgets the pages that changed nothing since a time.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn forget_clients(&self, before: DateTime<Utc>) -> Result<(), FileError> {
        sqlx::query("DELETE FROM file_clients WHERE changed_at < $1")
            .bind(to_millis(before))
            .execute(self.db().pool())
            .await?;
        Ok(())
    }

    /// Forgets the changes that were made before a time. What they made of the files stays.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn forget_changes(&self, before: DateTime<Utc>) -> Result<(), FileError> {
        sqlx::query("DELETE FROM file_changes WHERE created_at < $1")
            .bind(to_millis(before))
            .execute(self.db().pool())
            .await?;
        Ok(())
    }
}

/// Refuses changes to a revision that is not the last.
fn check_revision(file: &File, revision: i64) -> Result<(), FileError> {
    if file.revision == revision {
        return Ok(());
    }
    Err(FileError::Conflict("the file has changed since".to_owned()))
}

/// Writes what the changes made of a file.
async fn write_content(
    connection: &mut AnyConnection,
    id: &str,
    content: &str,
    new: &NewChanges<'_>,
) -> Result<(), FileError> {
    sqlx::query(
        "UPDATE files SET content = $1, bytes = $2, revision = $3, writer_id = $4, updated_at = $5 WHERE id = $6",
    )
    .bind(content)
    .bind(count_length(content))
    .bind(get_last_revision(new))
    .bind(new.user_id)
    .bind(to_millis(Utc::now()))
    .bind(id)
    .execute(connection)
    .await?;
    Ok(())
}

/// Keeps changes for the others who write in the file.
async fn keep_changes(
    connection: &mut AnyConnection,
    file: &File,
    new: &NewChanges<'_>,
) -> Result<(), FileError> {
    let now = to_millis(Utc::now());
    for (revision, change) in (new.revision + 1..).zip(new.changes) {
        sqlx::query(
            "INSERT INTO file_changes (file_id, revision, project_id, client_id, change, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(&file.id)
        .bind(revision)
        .bind(&file.project_id)
        .bind(new.client_id)
        .bind(serde_json::to_string(change).expect("a change is plain data"))
        .bind(now)
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// Notes up to where a page's changes are in the file, as the answer may not reach it, and forgets the page that was away
/// longest if there are too many.
async fn note_client(
    connection: &mut AnyConnection,
    file_id: &str,
    new: &NewChanges<'_>,
) -> Result<(), FileError> {
    sqlx::query(
        "INSERT INTO file_clients (file_id, client_id, revision, changed_at) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (file_id, client_id) DO UPDATE SET revision = excluded.revision, changed_at = excluded.changed_at",
    )
    .bind(file_id)
    .bind(new.client_id)
    .bind(get_last_revision(new))
    .bind(to_millis(Utc::now()))
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "DELETE FROM file_clients WHERE file_id = $1 AND changed_at <          (SELECT changed_at FROM file_clients WHERE file_id = $1 ORDER BY changed_at DESC LIMIT 1 OFFSET $2)",
    )
    .bind(file_id)
    .bind(MAX_CLIENTS)
    .execute(connection)
    .await?;
    Ok(())
}

// I, even I, am he who blots out your transgressions for my own sake; and I will not remember your sins. (Isaiah 43:25)
/// Forgets the oldest changes to the files of a project that has more of them than are kept.
async fn forget_old_changes(
    connection: &mut AnyConnection,
    project_id: &str,
) -> Result<(), FileError> {
    let rows = sqlx::query(
        "SELECT file_id, revision, CAST(LENGTH(change) AS BIGINT) AS letters FROM file_changes WHERE project_id = $1 \
         ORDER BY created_at DESC, revision DESC",
    )
    .bind(project_id)
    .fetch_all(&mut *connection)
    .await?;
    let mut letters = 0;
    for (count, row) in (1..).zip(&rows) {
        letters += row.try_get::<i64, _>("letters")?;
        if count <= MAX_KEPT && letters <= MAX_KEPT_LETTERS {
            continue;
        }
        sqlx::query("DELETE FROM file_changes WHERE file_id = $1 AND revision = $2")
            .bind(row.try_get::<String, _>("file_id")?)
            .bind(row.try_get::<i64, _>("revision")?)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

/// The revision of a file after changes to it.
fn get_last_revision(new: &NewChanges<'_>) -> i64 {
    new.revision + i64::try_from(new.changes.len()).unwrap_or_default()
}

/// A change from its row.
fn read_change(row: &AnyRow) -> Result<Change, FileError> {
    let change: String = row.try_get("change")?;
    Ok(Change {
        client_id: row.try_get("client_id")?,
        change: serde_json::from_str(&change).map_err(|error| sqlx::Error::ColumnDecode {
            index: "change".to_owned(),
            source: error.into(),
        })?,
    })
}
