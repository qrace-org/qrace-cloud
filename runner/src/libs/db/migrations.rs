// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The migrations of the schema: the Python backend's Alembic revisions 0001 to 0012,
//! recorded in `alembic_version` as Alembic records them
//!
//! On SQLite, a table is altered as Alembic alters it, by copying it, and each table, index
//! and column is written as Alembic writes it.

use sqlx::{AssertSqlSafe, PgConnection, SqliteConnection};

use crate::libs::db::{Db, DbError, ImmediateTransaction};

/// the newest revision
pub const HEAD: &str = "0017";
/// the table Alembic records the revision in, alike in SQLite and PostgreSQL
const VERSION_TABLE: &str = "CREATE TABLE alembic_version (\n\
    \tversion_num VARCHAR(32) NOT NULL, \n\
    \tCONSTRAINT alembic_version_pkc PRIMARY KEY (version_num)\n)";
const REVISIONS: [Revision; 17] = [
    Revision {
        id: "0001",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0001.sql"))],
        postgres: &[Step::Sql(include_str!("sql/postgres/0001.sql"))],
    },
    Revision {
        id: "0002",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0002.sql"))],
        postgres: &[Step::Sql("ALTER TABLE \"user\" DROP COLUMN password")],
    },
    Revision {
        id: "0003",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0003.sql"))],
        postgres: &[Step::Sql(include_str!("sql/postgres/0003.sql"))],
    },
    Revision {
        id: "0004",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0004.sql"))],
        postgres: &[Step::Sql(include_str!("sql/postgres/0004.sql"))],
    },
    Revision {
        id: "0005",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0005.sql"))],
        postgres: &[Step::Sql(
            "ALTER TABLE booking DROP COLUMN start_event_id;\n\
             ALTER TABLE booking DROP COLUMN end_event_id;\n\
             ALTER TABLE booking DROP COLUMN idle_timer_id",
        )],
    },
    Revision {
        id: "0006",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0006.sql"))],
        postgres: &[Step::Sql(include_str!("sql/sqlite/0006.sql"))],
    },
    Revision {
        id: "0007",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0007.sql"))],
        postgres: &[Step::Sql(include_str!("sql/sqlite/0007.sql"))],
    },
    Revision {
        id: "0008",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0008.sql"))],
        postgres: &[Step::Sql(include_str!("sql/postgres/0008.sql"))],
    },
    Revision {
        id: "0009",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0009.sql"))],
        postgres: &[Step::Sql(include_str!("sql/postgres/0009.sql"))],
    },
    Revision {
        id: "0010",
        sqlite: &[
            Step::Sql("ALTER TABLE booking ADD COLUMN device_name VARCHAR"),
            Step::GiveBookingsToDevice,
            Step::Sql(include_str!("sql/sqlite/0010.sql")),
        ],
        postgres: &[
            Step::Sql("ALTER TABLE booking ADD COLUMN device_name VARCHAR"),
            Step::GiveBookingsToDevice,
            Step::Sql(
                "ALTER TABLE booking ALTER COLUMN device_name SET NOT NULL;\n\
                 CREATE INDEX ix_booking_device_name ON booking (device_name)",
            ),
        ],
    },
    Revision {
        id: "0011",
        sqlite: &[Step::Sql(
            "ALTER TABLE job ADD COLUMN experiment_folder VARCHAR",
        )],
        postgres: &[Step::Sql(
            "ALTER TABLE job ADD COLUMN experiment_folder VARCHAR",
        )],
    },
    Revision {
        id: "0012",
        sqlite: &[
            Step::Sql("ALTER TABLE recalibration ADD COLUMN recipe VARCHAR"),
            Step::Sql(
                "ALTER TABLE recalibration ADD COLUMN is_cancel_requested \
                 BOOLEAN DEFAULT 0 NOT NULL",
            ),
        ],
        postgres: &[
            Step::Sql("ALTER TABLE recalibration ADD COLUMN recipe VARCHAR"),
            Step::Sql(
                "ALTER TABLE recalibration ADD COLUMN is_cancel_requested \
                 BOOLEAN DEFAULT false NOT NULL",
            ),
        ],
    },
    Revision {
        id: "0013",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0013.sql"))],
        postgres: &[Step::Sql(include_str!("sql/sqlite/0013.sql"))],
    },
    Revision {
        id: "0014",
        sqlite: &[
            Step::Sql("ALTER TABLE recalibration ADD COLUMN nodes VARCHAR"),
            Step::Sql(include_str!("sql/sqlite/0014.sql")),
        ],
        postgres: &[
            Step::Sql("ALTER TABLE recalibration ADD COLUMN nodes VARCHAR"),
            Step::Sql(include_str!("sql/sqlite/0014.sql")),
        ],
    },
    Revision {
        id: "0015",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0015.sql"))],
        postgres: &[Step::Sql(include_str!("sql/sqlite/0015.sql"))],
    },
    Revision {
        id: "0016",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0016.sql"))],
        postgres: &[Step::Sql(include_str!("sql/sqlite/0016.sql"))],
    },
    Revision {
        id: "0017",
        sqlite: &[Step::Sql(include_str!("sql/sqlite/0017.sql"))],
        postgres: &[Step::Sql(include_str!("sql/sqlite/0017.sql"))],
    },
];

/// What a revision does
#[derive(Clone, Copy)]
enum Step {
    // `'static`: the statement is part of the program, not read while it runs
    Sql(&'static str),
    /// Gives the bookings made before they were each a device's to the device migrating
    GiveBookingsToDevice,
}

/// A revision of the schema, and what it does in each database
struct Revision {
    id: &'static str,
    sqlite: &'static [Step],
    postgres: &'static [Step],
}

/// Brings the database to the newest schema. `device_name` is the device migrating it, to
/// which the bookings from before they were keyed by device go
pub async fn migrate(db: &Db, device_name: Option<&str>) -> Result<(), DbError> {
    upgrade_to(db, HEAD, device_name).await
}

/// Brings the database to the revision; one already at it or newer is left as it is
pub async fn upgrade_to(db: &Db, target: &str, device_name: Option<&str>) -> Result<(), DbError> {
    let target = find_position(target)?;
    let mut transaction = db.begin_immediate().await?;
    let applied = count_applied(&mut transaction).await?;
    for index in applied..=target {
        apply_revision(&mut transaction, index, device_name).await?;
    }
    transaction.commit().await
}

/// The revision the database is at; none before its first
pub async fn current_revision(db: &Db) -> Result<Option<String>, DbError> {
    match db {
        Db::Sqlite(pool) => read_sqlite_version(&mut *pool.acquire().await?).await,
        Db::Postgres(pool) => read_postgres_version(&mut *pool.acquire().await?).await,
    }
}

/// Where the revision of this id stands among them
fn find_position(id: &str) -> Result<usize, DbError> {
    for (index, revision) in REVISIONS.iter().enumerate() {
        if revision.id == id {
            return Ok(index);
        }
    }
    Err(DbError::UnknownRevision(id.to_owned()))
}

/// How many revisions the database has had
async fn count_applied(transaction: &mut ImmediateTransaction) -> Result<usize, DbError> {
    let current = match transaction {
        ImmediateTransaction::Sqlite(tx) => read_sqlite_version(tx).await?,
        ImmediateTransaction::Postgres(tx) => read_postgres_version(tx).await?,
    };
    match current {
        Some(current) => Ok(find_position(&current)? + 1),
        None => Ok(0),
    }
}

/// Runs the revision at `index`, and records it
async fn apply_revision(
    transaction: &mut ImmediateTransaction,
    index: usize,
    device_name: Option<&str>,
) -> Result<(), DbError> {
    let revision = &REVISIONS[index];
    let mut previous = None;
    if index > 0 {
        previous = Some(REVISIONS[index - 1].id);
    }
    match transaction {
        ImmediateTransaction::Sqlite(tx) => run_sqlite(tx, revision, previous, device_name).await,
        ImmediateTransaction::Postgres(tx) => {
            run_postgres(tx, revision, previous, device_name).await
        }
    }
}

/// Runs a revision on SQLite; `previous` is the id of the one before it, none for the first
async fn run_sqlite(
    connection: &mut SqliteConnection,
    revision: &Revision,
    previous: Option<&str>,
    device_name: Option<&str>,
) -> Result<(), DbError> {
    let is_first = previous.is_none();
    if is_first && !has_sqlite_table(connection, "alembic_version").await? {
        sqlx::raw_sql(VERSION_TABLE)
            .execute(&mut *connection)
            .await?;
    }
    // a database from before Alembic has the first tables already, as SQLModel made them
    let is_made = is_first && has_sqlite_table(connection, "user").await?;
    if !is_made {
        for step in revision.sqlite {
            run_sqlite_step(connection, *step, device_name).await?;
        }
    }
    let version = get_version_statement(revision.id, previous);
    sqlx::raw_sql(AssertSqlSafe(version))
        .execute(connection)
        .await?;
    Ok(())
}

/// Runs a revision on PostgreSQL; `previous` is the id of the one before it, none for the first
async fn run_postgres(
    connection: &mut PgConnection,
    revision: &Revision,
    previous: Option<&str>,
    device_name: Option<&str>,
) -> Result<(), DbError> {
    let is_first = previous.is_none();
    if is_first && !has_postgres_table(connection, "alembic_version").await? {
        sqlx::raw_sql(VERSION_TABLE)
            .execute(&mut *connection)
            .await?;
    }
    // a database from before Alembic has the first tables already, as SQLModel made them
    let is_made = is_first && has_postgres_table(connection, "\"user\"").await?;
    if !is_made {
        for step in revision.postgres {
            run_postgres_step(connection, *step, device_name).await?;
        }
    }
    let version = get_version_statement(revision.id, previous);
    sqlx::raw_sql(AssertSqlSafe(version))
        .execute(connection)
        .await?;
    Ok(())
}

/// Does one step of a revision on SQLite
async fn run_sqlite_step(
    connection: &mut SqliteConnection,
    step: Step,
    device_name: Option<&str>,
) -> Result<(), DbError> {
    match step {
        Step::Sql(sql) => {
            sqlx::raw_sql(sql).execute(connection).await?;
            Ok(())
        }
        Step::GiveBookingsToDevice => give_sqlite_bookings(connection, device_name).await,
    }
}

/// Does one step of a revision on PostgreSQL
async fn run_postgres_step(
    connection: &mut PgConnection,
    step: Step,
    device_name: Option<&str>,
) -> Result<(), DbError> {
    match step {
        Step::Sql(sql) => {
            sqlx::raw_sql(sql).execute(connection).await?;
            Ok(())
        }
        Step::GiveBookingsToDevice => give_postgres_bookings(connection, device_name).await,
    }
}

/// Gives a SQLite database's bookings to the device; only bookings there are need one
async fn give_sqlite_bookings(
    connection: &mut SqliteConnection,
    device_name: Option<&str>,
) -> Result<(), DbError> {
    let booking = sqlx::query("SELECT 1 FROM booking")
        .fetch_optional(&mut *connection)
        .await?;
    if booking.is_some() {
        let Some(device_name) = device_name else {
            return Err(DbError::NoMigratingDevice);
        };
        sqlx::query("UPDATE booking SET device_name = ?")
            .bind(device_name)
            .execute(connection)
            .await?;
    }
    Ok(())
}

/// Gives a PostgreSQL database's bookings to the device; only bookings there are need one
async fn give_postgres_bookings(
    connection: &mut PgConnection,
    device_name: Option<&str>,
) -> Result<(), DbError> {
    let booking = sqlx::query("SELECT 1 FROM booking")
        .fetch_optional(&mut *connection)
        .await?;
    if booking.is_some() {
        let Some(device_name) = device_name else {
            return Err(DbError::NoMigratingDevice);
        };
        sqlx::query("UPDATE booking SET device_name = $1")
            .bind(device_name)
            .execute(connection)
            .await?;
    }
    Ok(())
}

/// Whether the SQLite database has a table of this name
async fn has_sqlite_table(connection: &mut SqliteConnection, name: &str) -> Result<bool, DbError> {
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?")
            .bind(name)
            .fetch_one(connection)
            .await?;
    Ok(count > 0)
}

/// The revision a SQLite database records, if it records one
async fn read_sqlite_version(connection: &mut SqliteConnection) -> Result<Option<String>, DbError> {
    if !has_sqlite_table(connection, "alembic_version").await? {
        return Ok(None);
    }
    Ok(
        sqlx::query_scalar("SELECT version_num FROM alembic_version")
            .fetch_optional(connection)
            .await?,
    )
}

/// Whether the PostgreSQL database has a table of this name
async fn has_postgres_table(connection: &mut PgConnection, name: &str) -> Result<bool, DbError> {
    Ok(sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
        .bind(name)
        .fetch_one(connection)
        .await?)
}

/// The revision a PostgreSQL database records, if it records one
async fn read_postgres_version(connection: &mut PgConnection) -> Result<Option<String>, DbError> {
    if !has_postgres_table(connection, "alembic_version").await? {
        return Ok(None);
    }
    Ok(
        sqlx::query_scalar("SELECT version_num FROM alembic_version")
            .fetch_optional(connection)
            .await?,
    )
}

/// The statement that records the revision; both ids are this module's own
fn get_version_statement(id: &str, previous: Option<&str>) -> String {
    match previous {
        None => format!("INSERT INTO alembic_version (version_num) VALUES ('{id}')"),
        Some(previous) => format!(
            "UPDATE alembic_version SET version_num='{id}' \
             WHERE alembic_version.version_num = '{previous}'"
        ),
    }
}
