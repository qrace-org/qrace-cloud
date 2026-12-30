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

//! The SQL database of the runner, SQLite or PostgreSQL, in the schema and
//! formats the Python backend keeps, so that either can run on it: its connection, its
//! migrations, the statements the services run on it, and the file locks

mod connection;
mod error;
mod lock;
mod migrations;
pub mod sql;
pub mod time;

pub use connection::{Db, ImmediateTransaction};
pub use error::DbError;
pub use lock::FileLock;
pub use migrations::{HEAD, current_revision, migrate, upgrade_to};
pub use sqlx::Error as SqlError;
