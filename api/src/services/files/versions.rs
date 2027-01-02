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

//! What files were before.

use chrono::{DateTime, Utc};
use sqlx::any::AnyRow;
use sqlx::{AnyConnection, Row};
use uuid::Uuid;

use super::error::FileError;
use super::file::{File, OpenFile};
use super::history::PastVersion;
use super::store::{Files, check_room, check_version_count, count_length, find_file};
use crate::libs::db::time::{from_millis, to_millis};
use crate::services::accounts::OpenProject;

const COLUMNS: &str = "file_versions.id, file_id, project_id, bytes, message, users.email AS author, \
     file_versions.created_at";
const TABLES: &str = "file_versions LEFT JOIN users ON users.id = author_id";

/// What a file was at a time, without its content.
#[derive(Debug, Clone)]
pub struct Version {
    pub id: String,
    pub file_id: String,
    pub project_id: String,
    /// The length of its content.
    pub bytes: i64,
    /// Empty if its author said nothing of it.
    pub message: String,
    /// The email of who made it, unless they are gone.
    pub author: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// A version with its content.
#[derive(Debug, Clone)]
pub struct OpenVersion {
    pub version: Version,
    pub content: String,
}

impl Files {
    /// Keeps a file as it is now. If it is so since the last version, and there is nothing to say of it, that one is given.
    ///
    /// # Errors
    ///
    /// Fails if the project has no such file, or if its files would have more than `max_bytes`.
    pub async fn create_version(
        &self,
        project: &OpenProject,
        file_id: &str,
        author_id: &str,
        message: &str,
        max_bytes: i64,
    ) -> Result<OpenVersion, FileError> {
        let mut transaction = self.begin_change(project).await?;
        let OpenFile { file, content } = find_file(&mut transaction, project, file_id).await?;
        let last = find_last(&mut transaction, project, file_id).await?;
        if let Some(last) = last
            && last.content == content
            && message.is_empty()
        {
            return Ok(last);
        }
        let bytes = count_length(&content);
        check_room(&mut transaction, project.id(), bytes, max_bytes).await?;
        check_version_count(&mut transaction, project.id(), 1).await?;
        let version = PastVersion {
            content,
            message: message.to_owned(),
            created_at: Utc::now(),
        };
        let id = insert_version(&mut transaction, project, &file, author_id, &version).await?;
        transaction.commit().await?;
        self.get_version(project, file_id, &id).await
    }

    /// Lists the versions of a file, the newest first.
    ///
    /// # Errors
    ///
    /// Fails if the project has no such file.
    pub async fn list_versions(
        &self,
        project: &OpenProject,
        file_id: &str,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<Version>, FileError> {
        self.check_exists(project.id(), file_id).await?;
        let statement = format!(
            "SELECT {COLUMNS} FROM {TABLES} WHERE file_id = $1 \
             ORDER BY file_versions.created_at DESC, file_versions.id LIMIT $2 OFFSET $3"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(file_id)
            .bind(limit)
            .bind(skip)
            .fetch_all(self.db().pool())
            .await?;
        rows.iter().map(|row| read_version(row, project)).collect()
    }

    /// Lists the versions of all files of a project with what is in them, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_versions_of_project(
        &self,
        project: &OpenProject,
    ) -> Result<Vec<OpenVersion>, FileError> {
        let statement = format!(
            "SELECT {COLUMNS}, content FROM {TABLES} WHERE project_id = $1 \
             ORDER BY file_versions.created_at, file_versions.id DESC"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(project.id())
            .fetch_all(self.db().pool())
            .await?;
        rows.iter()
            .map(|row| read_open_version(row, project))
            .collect()
    }

    /// Lists the versions that a user made of the files of a project, with what is in them.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_versions_of_user(
        &self,
        project: &OpenProject,
        user_id: &str,
    ) -> Result<Vec<OpenVersion>, FileError> {
        let statement = format!(
            "SELECT {COLUMNS}, content FROM {TABLES} WHERE project_id = $1 AND author_id = $2 \
             ORDER BY file_versions.created_at"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(project.id())
            .bind(user_id)
            .fetch_all(self.db().pool())
            .await?;
        rows.iter()
            .map(|row| read_open_version(row, project))
            .collect()
    }

    /// Gets a version of a file, with its content.
    ///
    /// # Errors
    ///
    /// Fails if the file has no such version.
    pub async fn get_version(
        &self,
        project: &OpenProject,
        file_id: &str,
        id: &str,
    ) -> Result<OpenVersion, FileError> {
        let statement = format!(
            "SELECT {COLUMNS}, content FROM {TABLES} \
             WHERE project_id = $1 AND file_id = $2 AND file_versions.id = $3"
        );
        let row = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(project.id())
            .bind(file_id)
            .bind(id)
            .fetch_optional(self.db().pool())
            .await?;
        read_open_version(&row.ok_or(FileError::NotFound("version"))?, project)
    }

    /// Finds the file that a version in a project is of.
    ///
    /// # Errors
    ///
    /// Fails if the project has no such version.
    pub async fn find_file_of(
        &self,
        project_id: &str,
        version_id: &str,
    ) -> Result<String, FileError> {
        let statement = "SELECT file_id FROM file_versions WHERE project_id = $1 AND id = $2";
        sqlx::query_scalar(statement)
            .bind(project_id)
            .bind(version_id)
            .fetch_optional(self.db().pool())
            .await?
            .ok_or(FileError::NotFound("version"))
    }

    /// Deletes a version. The file stays as it is.
    ///
    /// # Errors
    ///
    /// Fails if the file has no such version.
    pub async fn delete_version(
        &self,
        project: &OpenProject,
        file_id: &str,
        id: &str,
    ) -> Result<(), FileError> {
        let statement =
            "DELETE FROM file_versions WHERE project_id = $1 AND file_id = $2 AND id = $3";
        let deleted = sqlx::query(statement)
            .bind(project.id())
            .bind(file_id)
            .bind(id)
            .execute(self.db().pool())
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(FileError::NotFound("version"));
        }
        Ok(())
    }
}

/// Keeps a version of a file, and gives its id. Whether there is room for it is for the caller to look at.
pub(super) async fn insert_version(
    connection: &mut AnyConnection,
    project: &OpenProject,
    file: &File,
    author_id: &str,
    version: &PastVersion,
) -> Result<String, FileError> {
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO file_versions (id, file_id, project_id, content, bytes, message, author_id, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(&id)
    .bind(&file.id)
    .bind(&file.project_id)
    .bind(project.seal(&version.content, &label_version(&file.id, &id)))
    .bind(count_length(&version.content))
    .bind(project.seal(&version.message, &label_message(&file.id, &id)))
    .bind(author_id)
    .bind(to_millis(version.created_at))
    .execute(connection)
    .await?;
    Ok(id)
}

/// Finds the newest version of a file, if it has one.
async fn find_last(
    connection: &mut AnyConnection,
    project: &OpenProject,
    file_id: &str,
) -> Result<Option<OpenVersion>, FileError> {
    let statement = format!(
        "SELECT {COLUMNS}, content FROM {TABLES} WHERE file_id = $1 \
         ORDER BY file_versions.created_at DESC, file_versions.id LIMIT 1"
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(statement))
        .bind(file_id)
        .fetch_optional(connection)
        .await?;
    row.as_ref()
        .map(|row| read_open_version(row, project))
        .transpose()
}

/// A version with its content from its row.
fn read_open_version(row: &AnyRow, project: &OpenProject) -> Result<OpenVersion, FileError> {
    let version = read_version(row, project)?;
    let label = label_version(&version.file_id, &version.id);
    Ok(OpenVersion {
        content: project.open(row.try_get("content")?, &label)?,
        version,
    })
}

/// A version from its row.
fn read_version(row: &AnyRow, project: &OpenProject) -> Result<Version, FileError> {
    let (id, file_id): (String, String) = (row.try_get("id")?, row.try_get("file_id")?);
    Ok(Version {
        project_id: row.try_get("project_id")?,
        bytes: row.try_get("bytes")?,
        message: project.open(row.try_get("message")?, &label_message(&file_id, &id))?,
        author: row.try_get("author")?,
        created_at: from_millis(row.try_get("created_at")?),
        id,
        file_id,
    })
}

/// What the content of a version is, for who encrypts it.
pub(super) fn label_version(file_id: &str, id: &str) -> String {
    format!("the content of version {id} of file {file_id}")
}

/// What the message of a version is, for who encrypts it.
pub(super) fn label_message(file_id: &str, id: &str) -> String {
    format!("the message of version {id} of file {file_id}")
}
