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

//! The files that the database holds.

use std::collections::HashSet;

use chrono::Utc;
use sqlx::any::AnyRow;
use sqlx::{Any, AnyConnection, Row, Transaction};
use uuid::Uuid;

use super::check::check_circuit;
use super::error::FileError;
use super::file::{File, NewFile, OpenFile};
use super::history::PastVersion;
use super::path::{check_file_path, check_folder_path};
use super::versions::insert_version;
use crate::libs::db::Db;
use crate::libs::db::time::{from_millis, to_millis};
use crate::services::accounts::OpenProject;

const COLUMNS: &str = "id, project_id, path, bytes, revision, created_at, updated_at";
/// How many files a project may have.
pub(super) const MAX_FILES: usize = 1000;
/// How many versions the files of a project may have together, as an empty one takes none of its bytes.
const MAX_VERSIONS: usize = 10_000;
/// The longest content of a file, in bytes.
const MAX_BYTES: i64 = 1 << 20;

/// The files of the projects, for who has opened them.
#[derive(Debug, Clone)]
pub struct Files {
    db: Db,
}

impl Files {
    /// The files in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// The database that they are in.
    pub(super) fn db(&self) -> &Db {
        &self.db
    }

    /// Lists the files of a project, by path.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list(&self, project: &OpenProject) -> Result<Vec<File>, FileError> {
        let mut connection = self.db.pool().acquire().await?;
        list_all(&mut connection, project).await
    }

    /// Lists the files of a project that a user changed last, or all if it is theirs alone, with what is in them.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_of_user(
        &self,
        project: &OpenProject,
        user_id: &str,
    ) -> Result<Vec<OpenFile>, FileError> {
        let statement = format!(
            "SELECT {COLUMNS}, content FROM files WHERE project_id = $1 AND (writer_id = $2 \
             OR project_id IN (SELECT id FROM projects WHERE owner_id = $2 AND is_personal = 1)) ORDER BY path"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(project.id())
            .bind(user_id)
            .fetch_all(self.db.pool())
            .await?;
        read_open_files(&rows, project)
    }

    /// Lists the files in a folder of a project and in those below it, with what is in them. An empty path is all files.
    ///
    /// # Errors
    ///
    /// Fails if nothing is in the folder.
    pub async fn list_open(
        &self,
        project: &OpenProject,
        folder: &str,
    ) -> Result<Vec<OpenFile>, FileError> {
        let statement =
            format!("SELECT {COLUMNS}, content FROM files WHERE project_id = $1 ORDER BY path");
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(project.id())
            .fetch_all(self.db.pool())
            .await?;
        let mut found = read_open_files(&rows, project)?;
        found.retain(|open| folder.is_empty() || is_in_folder(&open.file.path, folder));
        if found.is_empty() {
            return Err(FileError::NotFound("folder"));
        }
        Ok(found)
    }

    /// The bytes that the files of a project have together, with their versions.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn count_bytes(&self, project_id: &str) -> Result<i64, FileError> {
        let mut connection = self.db.pool().acquire().await?;
        count_bytes(&mut connection, project_id).await
    }

    /// Gets a file of a project, with its content.
    ///
    /// # Errors
    ///
    /// Fails if the project has no such file.
    pub async fn get(&self, project: &OpenProject, id: &str) -> Result<OpenFile, FileError> {
        let mut connection = self.db.pool().acquire().await?;
        find_file(&mut connection, project, id).await
    }

    /// Fails unless a project has a file.
    ///
    /// # Errors
    ///
    /// Fails if it does not, or if the database does.
    pub async fn check_exists(&self, project_id: &str, id: &str) -> Result<(), FileError> {
        let statement = "SELECT COUNT(*) FROM files WHERE project_id = $1 AND id = $2";
        let count: i64 = sqlx::query_scalar(statement)
            .bind(project_id)
            .bind(id)
            .fetch_one(self.db.pool())
            .await?;
        if count == 0 {
            return Err(FileError::NotFound("file"));
        }
        Ok(())
    }

    /// Creates a file, unless the files of its project would have more than `max_bytes` with it.
    ///
    /// # Errors
    ///
    /// Fails if the path is none or is taken, if the content is no circuit, or if the project has no room.
    pub async fn create(&self, new: &NewFile<'_>, max_bytes: i64) -> Result<File, FileError> {
        self.create_with_versions(new, &[], max_bytes).await
    }

    /// Creates a file as [`Files::create`] does, with what it was before, the oldest first. They are all kept or none.
    ///
    /// # Errors
    ///
    /// Fails as that does.
    pub async fn create_with_versions(
        &self,
        new: &NewFile<'_>,
        versions: &[PastVersion],
        max_bytes: i64,
    ) -> Result<File, FileError> {
        check_file_path(new.path)?;
        let content = unify_line_ends(new.content);
        check_content(&content)?;
        check_circuit(&content)?;
        let bytes = count_length(&content);
        let version_bytes: i64 = versions.iter().map(|v| count_length(&v.content)).sum();
        let id = Uuid::new_v4().to_string();
        let project = new.project;
        let mut transaction = self.begin_change(project).await?;
        check_count(&mut transaction, project.id()).await?;
        let added_bytes = bytes + version_bytes;
        check_room(&mut transaction, project.id(), added_bytes, max_bytes).await?;
        check_paths(&mut transaction, project, &[(&id, new.path)]).await?;
        sqlx::query(
            "INSERT INTO files (id, project_id, path, content, bytes, revision, writer_id, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, 0, $6, $7, $7)",
        )
        .bind(&id)
        .bind(project.id())
        .bind(project.seal(new.path, &label_path(&id)))
        .bind(project.seal(&content, &label_content(&id, 0)))
        .bind(bytes)
        .bind(new.user_id)
        .bind(to_millis(Utc::now()))
        .execute(&mut *transaction)
        .await
        .map_err(path_conflict)?;
        let created = find_file(&mut transaction, project, &id).await?.file;
        check_version_count(&mut transaction, project.id(), versions.len()).await?;
        for version in versions {
            insert_version(&mut transaction, project, &created, new.user_id, version).await?;
        }
        transaction.commit().await?;
        Ok(created)
    }

    /// Gives a file another path, which may be in another folder.
    ///
    /// # Errors
    ///
    /// Fails if the project has no such file, or if the path is none or is taken.
    pub async fn rename(
        &self,
        project: &OpenProject,
        id: &str,
        path: &str,
    ) -> Result<File, FileError> {
        check_file_path(path)?;
        let mut transaction = self.begin_change(project).await?;
        find_file(&mut transaction, project, id).await?;
        check_paths(&mut transaction, project, &[(id, path)]).await?;
        set_path(&mut transaction, project, id, path).await?;
        let renamed = find_file(&mut transaction, project, id).await?;
        transaction.commit().await?;
        Ok(renamed.file)
    }

    /// Gives a folder another path, with all that is in it.
    ///
    /// # Errors
    ///
    /// Fails if nothing is in the folder, if a path is none or is taken, or if the folder would be in itself.
    pub async fn rename_folder(
        &self,
        project: &OpenProject,
        from: &str,
        to: &str,
    ) -> Result<(), FileError> {
        check_folder_path(to)?;
        if is_in_folder(to, from) {
            return Err(FileError::Conflict(
                "a folder cannot be in itself".to_owned(),
            ));
        }
        let mut transaction = self.begin_change(project).await?;
        let mut files = list_folder(&mut transaction, project, from).await?;
        // A file may get the path that a shorter one had, which has to be gone by then.
        files.sort_by_key(|file| file.path.len());
        for file in &mut files {
            file.path = format!("{to}{}", &file.path[from.len()..]);
            check_file_path(&file.path)?;
        }
        let paths: Vec<_> = files.iter().map(|f| (&*f.id, &*f.path)).collect();
        check_paths(&mut transaction, project, &paths).await?;
        for (id, path) in paths {
            set_path(&mut transaction, project, id, path).await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Deletes a file, and gives what it was.
    ///
    /// # Errors
    ///
    /// Fails if the project has no such file.
    pub async fn delete(&self, project: &OpenProject, id: &str) -> Result<File, FileError> {
        let mut transaction = self.begin_change(project).await?;
        let file = find_file(&mut transaction, project, id).await?.file;
        delete_file(&mut transaction, &file.id).await?;
        transaction.commit().await?;
        Ok(file)
    }

    /// Deletes a folder with all that is in it, and gives the files that were there.
    ///
    /// # Errors
    ///
    /// Fails if nothing is in the folder.
    pub async fn delete_folder(
        &self,
        project: &OpenProject,
        folder: &str,
    ) -> Result<Vec<File>, FileError> {
        let mut transaction = self.begin_change(project).await?;
        let files = list_folder(&mut transaction, project, folder).await?;
        for file in &files {
            delete_file(&mut transaction, &file.id).await?;
        }
        transaction.commit().await?;
        Ok(files)
    }

    /// Begins a change to the files of a project. Another one waits until it is done, so what is read meanwhile stays true.
    ///
    /// # Errors
    ///
    /// Fails if the project has another key than when it was opened, or none any more, or if the database fails.
    pub async fn begin_change(
        &self,
        project: &OpenProject,
    ) -> Result<Transaction<'static, Any>, FileError> {
        let mut transaction = self.db.begin().await?;
        // Changes nothing, but PostgreSQL has the other one wait for the row.
        sqlx::query("UPDATE projects SET is_active = is_active WHERE id = $1")
            .bind(project.id())
            .execute(&mut *transaction)
            .await?;
        project.check_current(&mut transaction).await?;
        Ok(transaction)
    }
}

/// Finds a file of a project.
pub(super) async fn find_file(
    connection: &mut AnyConnection,
    project: &OpenProject,
    id: &str,
) -> Result<OpenFile, FileError> {
    let statement =
        format!("SELECT {COLUMNS}, content FROM files WHERE project_id = $1 AND id = $2");
    let row = sqlx::query(sqlx::AssertSqlSafe(statement))
        .bind(project.id())
        .bind(id)
        .fetch_optional(connection)
        .await?;
    read_open_file(&row.ok_or(FileError::NotFound("file"))?, project)
}

/// Lists the files of a project, by path.
async fn list_all(
    connection: &mut AnyConnection,
    project: &OpenProject,
) -> Result<Vec<File>, FileError> {
    let statement = format!("SELECT {COLUMNS} FROM files WHERE project_id = $1 ORDER BY path");
    let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
        .bind(project.id())
        .fetch_all(connection)
        .await?;
    let files = rows.iter().map(|row| read_file(row, project));
    let mut files = files.collect::<Result<Vec<_>, _>>()?;
    if project.is_encrypted() {
        // The database does not know in which order they are.
        files.sort_by(|one, other| one.path.cmp(&other.path));
    }
    Ok(files)
}

/// Lists the files in a folder and in those below it. There is one at least.
async fn list_folder(
    connection: &mut AnyConnection,
    project: &OpenProject,
    folder: &str,
) -> Result<Vec<File>, FileError> {
    let mut found = list_all(connection, project).await?;
    found.retain(|file| is_in_folder(&file.path, folder));
    if found.is_empty() {
        return Err(FileError::NotFound("folder"));
    }
    Ok(found)
}

/// Refuses paths for files of an encrypted project that others of its files have. Of one that is not encrypted, the database does.
async fn check_paths(
    connection: &mut AnyConnection,
    project: &OpenProject,
    new: &[(&str, &str)],
) -> Result<(), FileError> {
    if !project.is_encrypted() {
        return Ok(());
    }
    let (ids, paths): (HashSet<&str>, HashSet<&str>) = new.iter().copied().unzip();
    let files = list_all(connection, project).await?;
    let mut others = files.iter().filter(|file| !ids.contains(&*file.id));
    if others.any(|file| paths.contains(&*file.path)) {
        return Err(taken_path());
    }
    Ok(())
}

/// Gives a file another path.
async fn set_path(
    connection: &mut AnyConnection,
    project: &OpenProject,
    id: &str,
    path: &str,
) -> Result<(), FileError> {
    sqlx::query("UPDATE files SET path = $1 WHERE id = $2")
        .bind(project.seal(path, &label_path(id)))
        .bind(id)
        .execute(connection)
        .await
        .map_err(path_conflict)?;
    Ok(())
}

/// Deletes a file.
async fn delete_file(connection: &mut AnyConnection, id: &str) -> Result<(), FileError> {
    sqlx::query("DELETE FROM files WHERE id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

/// Whether a path is a folder, or leads to something in it.
fn is_in_folder(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Writes the end of every line as the editor does, which counts it as one letter.
pub(super) fn unify_line_ends(content: &str) -> String {
    content.replace("\r\n", "\n").replace('\r', "\n")
}

/// Refuses a content that is too long, or has a character that no file has.
pub(super) fn check_content(content: &str) -> Result<(), FileError> {
    if count_length(content) > MAX_BYTES {
        return Err(FileError::Invalid("a file has at most 1 MiB".to_owned()));
    }
    // PostgreSQL keeps no NUL, and the editor no other end of a line than its own.
    if content.contains(['\0', '\r']) {
        return Err(FileError::Invalid(
            "the file has a character that no text has".to_owned(),
        ));
    }
    Ok(())
}

/// Refuses another file if a project has as many as it may.
async fn check_count(connection: &mut AnyConnection, project_id: &str) -> Result<(), FileError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM files WHERE project_id = $1")
        .bind(project_id)
        .fetch_one(connection)
        .await?;
    if usize::try_from(count).is_ok_and(|count| count >= MAX_FILES) {
        return Err(FileError::Conflict(format!(
            "a project has at most {MAX_FILES} files"
        )));
    }
    Ok(())
}

/// Refuses more versions than a project may have.
pub(super) async fn check_version_count(
    connection: &mut AnyConnection,
    project_id: &str,
    added: usize,
) -> Result<(), FileError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM file_versions WHERE project_id = $1")
        .bind(project_id)
        .fetch_one(connection)
        .await?;
    if usize::try_from(count).is_ok_and(|count| count + added > MAX_VERSIONS) {
        return Err(FileError::Conflict(format!(
            "the files of a project have at most {MAX_VERSIONS} versions: delete some that are done with"
        )));
    }
    Ok(())
}

/// Refuses to add bytes to a project whose files would then have more than `max_bytes`. To take some away is always fine.
pub(super) async fn check_room(
    connection: &mut AnyConnection,
    project_id: &str,
    added_bytes: i64,
    max_bytes: i64,
) -> Result<(), FileError> {
    if added_bytes > 0 && count_bytes(connection, project_id).await? + added_bytes > max_bytes {
        return Err(FileError::Conflict(
            "the project has no room for it: delete files or versions that are done with"
                .to_owned(),
        ));
    }
    Ok(())
}

/// The bytes that the files of a project have together, with their versions.
async fn count_bytes(connection: &mut AnyConnection, project_id: &str) -> Result<i64, FileError> {
    let statement = "SELECT CAST(COALESCE(SUM(bytes), 0) AS BIGINT) FROM \
         (SELECT bytes FROM files WHERE project_id = $1 \
          UNION ALL SELECT bytes FROM file_versions WHERE project_id = $1) AS kept";
    Ok(sqlx::query_scalar(statement)
        .bind(project_id)
        .fetch_one(connection)
        .await?)
}

/// The bytes of a content, as the database has them.
pub(super) fn count_length(content: &str) -> i64 {
    i64::try_from(content.len()).unwrap_or(i64::MAX)
}

/// Files with their contents from their rows, by path.
fn read_open_files(rows: &[AnyRow], project: &OpenProject) -> Result<Vec<OpenFile>, FileError> {
    let files = rows.iter().map(|row| read_open_file(row, project));
    let mut files = files.collect::<Result<Vec<_>, _>>()?;
    if project.is_encrypted() {
        files.sort_by(|one, other| one.file.path.cmp(&other.file.path));
    }
    Ok(files)
}

/// A file with its content from its row.
fn read_open_file(row: &AnyRow, project: &OpenProject) -> Result<OpenFile, FileError> {
    let file = read_file(row, project)?;
    let label = label_content(&file.id, file.revision);
    Ok(OpenFile {
        content: project.open(row.try_get("content")?, &label)?,
        file,
    })
}

/// A file from its row.
fn read_file(row: &AnyRow, project: &OpenProject) -> Result<File, FileError> {
    let id: String = row.try_get("id")?;
    Ok(File {
        project_id: row.try_get("project_id")?,
        path: project.open(row.try_get("path")?, &label_path(&id))?,
        bytes: row.try_get("bytes")?,
        revision: row.try_get("revision")?,
        created_at: from_millis(row.try_get("created_at")?),
        updated_at: from_millis(row.try_get("updated_at")?),
        id,
    })
}

/// What the path of a file is, for who encrypts it.
pub(super) fn label_path(id: &str) -> String {
    format!("the path of file {id}")
}

/// What the content of a file is at a revision, so that nobody puts an older one in its place.
pub(super) fn label_content(id: &str, revision: i64) -> String {
    format!("the content of file {id} at revision {revision}")
}

fn taken_path() -> FileError {
    FileError::Conflict("another file has that path".to_owned())
}

/// What a refused path means to the one who chose it.
fn path_conflict(error: sqlx::Error) -> FileError {
    let kind = error.as_database_error();
    if kind.is_some_and(|error| error.is_unique_violation()) {
        taken_path()
    } else if kind.is_some_and(|error| error.is_foreign_key_violation()) {
        FileError::NotFound("project")
    } else {
        error.into()
    }
}
