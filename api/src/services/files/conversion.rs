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

//! The files of a project whose owner has it encrypted, or not any more.

use sqlx::{AnyConnection, Row};

use super::changes::label_change;
use super::error::FileError;
use super::store::{Files, label_content, label_path};
use super::versions::{label_message, label_version};
use crate::services::accounts::{Conversion, OpenProject};

impl Files {
    /// Writes all that a project has of files anew, as it is to be stored from now on.
    ///
    /// # Errors
    ///
    /// Fails if something in it does not open. Then nothing may be kept of this.
    pub async fn convert(&self, conversion: &mut Conversion) -> Result<(), FileError> {
        let Conversion {
            transaction,
            before,
            after,
        } = conversion;
        convert_files(transaction, before, after).await?;
        convert_changes(transaction, before, after).await?;
        convert_versions(transaction, before, after).await
    }
}

async fn convert_files(
    connection: &mut AnyConnection,
    before: &OpenProject,
    after: &OpenProject,
) -> Result<(), FileError> {
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM files WHERE project_id = $1")
        .bind(before.id())
        .fetch_all(&mut *connection)
        .await?;
    // One by one, as together they may take much memory.
    for id in ids {
        let row = sqlx::query("SELECT path, content, revision FROM files WHERE id = $1")
            .bind(&id)
            .fetch_one(&mut *connection)
            .await?;
        let path = label_path(&id);
        let content = label_content(&id, row.try_get("revision")?);
        sqlx::query("UPDATE files SET path = $1, content = $2 WHERE id = $3")
            .bind(after.seal(&before.open(row.try_get("path")?, &path)?, &path))
            .bind(after.seal(&before.open(row.try_get("content")?, &content)?, &content))
            .bind(&id)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

async fn convert_changes(
    connection: &mut AnyConnection,
    before: &OpenProject,
    after: &OpenProject,
) -> Result<(), FileError> {
    let rows =
        sqlx::query("SELECT file_id, revision, change FROM file_changes WHERE project_id = $1")
            .bind(before.id())
            .fetch_all(&mut *connection)
            .await?;
    for row in &rows {
        let (id, revision): (String, i64) = (row.try_get("file_id")?, row.try_get("revision")?);
        let label = label_change(&id, revision);
        sqlx::query("UPDATE file_changes SET change = $1 WHERE file_id = $2 AND revision = $3")
            .bind(after.seal(&before.open(row.try_get("change")?, &label)?, &label))
            .bind(&id)
            .bind(revision)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

async fn convert_versions(
    connection: &mut AnyConnection,
    before: &OpenProject,
    after: &OpenProject,
) -> Result<(), FileError> {
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM file_versions WHERE project_id = $1")
        .bind(before.id())
        .fetch_all(&mut *connection)
        .await?;
    for id in ids {
        let statement = "SELECT file_id, content, message FROM file_versions WHERE id = $1";
        let row = sqlx::query(statement)
            .bind(&id)
            .fetch_one(&mut *connection)
            .await?;
        let file_id: String = row.try_get("file_id")?;
        let (content, message) = (label_version(&file_id, &id), label_message(&file_id, &id));
        sqlx::query("UPDATE file_versions SET content = $1, message = $2 WHERE id = $3")
            .bind(after.seal(&before.open(row.try_get("content")?, &content)?, &content))
            .bind(after.seal(&before.open(row.try_get("message")?, &message)?, &message))
            .bind(&id)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}
