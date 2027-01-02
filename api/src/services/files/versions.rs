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
        project_id: &str,
        file_id: &str,
        author_id: &str,
        message: &str,
        max_bytes: i64,
    ) -> Result<OpenVersion, FileError> {
        let mut transaction = self.begin_change(project_id).await?;
        let OpenFile { file, content } = find_file(&mut transaction, project_id, file_id).await?;
        let last = find_last(&mut transaction, file_id).await?;
        if let Some(last) = last
            && last.content == content
            && message.is_empty()
        {
            return Ok(last);
        }
        let bytes = count_length(&content);
        check_room(&mut transaction, project_id, bytes, max_bytes).await?;
        check_version_count(&mut transaction, project_id, 1).await?;
        let version = PastVersion {
            content,
            message: message.to_owned(),
            created_at: Utc::now(),
        };
        let id = insert_version(&mut transaction, &file, author_id, &version).await?;
        transaction.commit().await?;
        self.get_version(project_id, file_id, &id).await
    }

    /// Lists the versions of a file, the newest first.
    ///
    /// # Errors
    ///
    /// Fails if the project has no such file.
    pub async fn list_versions(
        &self,
        project_id: &str,
        file_id: &str,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<Version>, FileError> {
        self.check_exists(project_id, file_id).await?;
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
        rows.iter().map(read_version).collect()
    }

    /// Lists the versions of all files of a project with what is in them, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_versions_of_project(
        &self,
        project_id: &str,
    ) -> Result<Vec<OpenVersion>, FileError> {
        let statement = format!(
            "SELECT {COLUMNS}, content FROM {TABLES} WHERE project_id = $1 \
             ORDER BY file_versions.created_at, file_versions.id DESC"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(project_id)
            .fetch_all(self.db().pool())
            .await?;
        rows.iter().map(read_open_version).collect()
    }

    /// Lists the versions that a user made in the projects that they are in, with what is in them.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_versions_of_user(
        &self,
        user_id: &str,
    ) -> Result<Vec<OpenVersion>, FileError> {
        let statement = format!(
            "SELECT {COLUMNS}, content FROM {TABLES} WHERE author_id = $1 \
             AND project_id IN (SELECT project_id FROM project_members WHERE user_id = $1) \
             ORDER BY file_versions.created_at"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(user_id)
            .fetch_all(self.db().pool())
            .await?;
        rows.iter().map(read_open_version).collect()
    }

    /// Gets a version of a file, with its content.
    ///
    /// # Errors
    ///
    /// Fails if the file has no such version.
    pub async fn get_version(
        &self,
        project_id: &str,
        file_id: &str,
        id: &str,
    ) -> Result<OpenVersion, FileError> {
        let statement = format!(
            "SELECT {COLUMNS}, content FROM {TABLES} \
             WHERE project_id = $1 AND file_id = $2 AND file_versions.id = $3"
        );
        let row = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(project_id)
            .bind(file_id)
            .bind(id)
            .fetch_optional(self.db().pool())
            .await?;
        read_open_version(&row.ok_or(FileError::NotFound("version"))?)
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
        project_id: &str,
        file_id: &str,
        id: &str,
    ) -> Result<(), FileError> {
        let statement =
            "DELETE FROM file_versions WHERE project_id = $1 AND file_id = $2 AND id = $3";
        let deleted = sqlx::query(statement)
            .bind(project_id)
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
    .bind(&version.content)
    .bind(count_length(&version.content))
    .bind(&version.message)
    .bind(author_id)
    .bind(to_millis(version.created_at))
    .execute(connection)
    .await?;
    Ok(id)
}

/// Finds the newest version of a file, if it has one.
async fn find_last(
    connection: &mut AnyConnection,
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
    row.as_ref().map(read_open_version).transpose()
}

/// A version with its content from its row.
fn read_open_version(row: &AnyRow) -> Result<OpenVersion, FileError> {
    Ok(OpenVersion {
        version: read_version(row)?,
        content: row.try_get("content")?,
    })
}

/// A version from its row.
fn read_version(row: &AnyRow) -> Result<Version, FileError> {
    Ok(Version {
        id: row.try_get("id")?,
        file_id: row.try_get("file_id")?,
        project_id: row.try_get("project_id")?,
        bytes: row.try_get("bytes")?,
        message: row.try_get("message")?,
        author: row.try_get("author")?,
        created_at: from_millis(row.try_get("created_at")?),
    })
}
