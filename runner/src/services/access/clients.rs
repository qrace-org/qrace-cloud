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

//! The clients an admin has registered with a device: programs that use it without the cloud, each
//! with a key of its own
//!
//! They are read from their file at every request of a client's, so that one taken out of it
//! is refused from its next request on.

use std::collections::BTreeMap;
use std::fs::{File, Metadata};
use std::io::Read;
use std::net::IpAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use ipnet::IpNet;
use serde::{Deserialize, Deserializer};

use crate::libs::cloud::{KeyError, PublicKey};

/// The start of the ids of the clients' users, which no user of the cloud's has
const USER_ID_PREFIX: &str = "client:";
const MAX_NAME_LENGTH: usize = 64;
/// the least that is advised for keys used after 2030
const MIN_KEY_BITS: usize = 3072;
/// the permissions that let others than its owner write to a file or a folder
const WRITABLE_BY_OTHERS: u32 = 0o022;

/// A client, and what it may do
#[derive(Debug, Clone)]
pub struct Client {
    pub name: String,
    pub public_key: PublicKey,
    /// whether its jobs may be pulse-level
    pub is_pulse_allowed: bool,
    pub expires_at: DateTime<Utc>,
    /// the networks it may send requests from
    pub networks: Vec<IpNet>,
}

/// Why the clients' file cannot be used
#[derive(Debug, thiserror::Error)]
pub enum ClientsError {
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
    #[error("{0}: {1}")]
    Invalid(String, String),
    #[error("{0} can be written by others than its owner")]
    WritableByOthers(String),
    #[error("client '{0}': {1}")]
    Key(String, KeyError),
}

/// The clients' file
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClientsFile {
    #[serde(default)]
    clients: BTreeMap<String, ClientEntry>,
}

/// A client's entry in the file
// what limits a client has no default, so that an admin has to choose it
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClientEntry {
    public_key_path: PathBuf,
    #[serde(default)]
    is_pulse_allowed: bool,
    #[serde(deserialize_with = "read_time")]
    expires_at: DateTime<Utc>,
    networks: Vec<IpNet>,
}

impl Client {
    /// Whether the client may send requests from the address
    pub fn is_allowed_from(&self, address: IpAddr) -> bool {
        // an IPv4 address that reached an IPv6 socket is written as an IPv6 one
        let address = address.to_canonical();
        self.networks
            .iter()
            .any(|network| network.contains(&address))
    }

    /// Whether the client's registration has run out
    pub fn is_expired(&self) -> bool {
        self.expires_at <= Utc::now()
    }
}

/// Reads every client of the file, to find what is wrong in it before a client does
pub fn read_all(file: &Path) -> Result<Vec<Client>, ClientsError> {
    let mut clients = Vec::new();
    for (name, entry) in read_entries(file)? {
        clients.push(read_client(file, name, entry)?);
    }
    Ok(clients)
}

/// Reads the client of the name, if the file has it
pub fn read_one(file: &Path, name: &str) -> Result<Option<Client>, ClientsError> {
    match read_entries(file)?.remove_entry(name) {
        Some((name, entry)) => read_client(file, name, entry).map(Some),
        None => Ok(None),
    }
}

/// The id that a client's user is kept under, or the client itself where it names no user
pub fn get_user_id(client_name: &str, user: &str) -> String {
    if user.is_empty() {
        return format!("{USER_ID_PREFIX}{client_name}");
    }
    format!("{USER_ID_PREFIX}{client_name}:{user}")
}

/// Whether the id is of a client's user, whom the cloud does not know
pub fn is_client_user(user_id: &str) -> bool {
    user_id.starts_with(USER_ID_PREFIX)
}

/// The entries of the clients' file, by the clients' names
fn read_entries(file: &Path) -> Result<BTreeMap<String, ClientEntry>, ClientsError> {
    let refused = |reason: String| ClientsError::Invalid(file.display().to_string(), reason);
    let text = read_protected_file(file)?;
    let content: ClientsFile = toml::from_str(&text).map_err(|error| refused(error.to_string()))?;
    for name in content.clients.keys() {
        if !is_name(name) {
            return Err(refused(format!(
                "the client name '{name}' is not 1 to {MAX_NAME_LENGTH} letters, digits, '-', '_' or '.'"
            )));
        }
    }
    Ok(content.clients)
}

/// The client of an entry, with its key, whose path is from the clients' file
fn read_client(file: &Path, name: String, entry: ClientEntry) -> Result<Client, ClientsError> {
    let key_file = get_folder(file).join(entry.public_key_path);
    let pem = read_protected_file(&key_file)?;
    let public_key =
        PublicKey::from_pem(&pem).map_err(|error| ClientsError::Key(name.clone(), error))?;
    if public_key.bit_count() < MIN_KEY_BITS {
        return Err(ClientsError::Invalid(
            key_file.display().to_string(),
            format!("the key has less than {MIN_KEY_BITS} bits"),
        ));
    }
    Ok(Client {
        name,
        public_key,
        is_pulse_allowed: entry.is_pulse_allowed,
        expires_at: entry.expires_at,
        networks: entry.networks,
    })
}

/// The text of a file that only its owner may write or replace
fn read_protected_file(path: &Path) -> Result<String, ClientsError> {
    let failed = |error| ClientsError::Io(path.display().to_string(), error);
    // who can write to its folder, or to that of a link to it, can put another file in its place
    let real_path = path.canonicalize().map_err(failed)?;
    for folder in [get_folder(path), get_folder(&real_path)] {
        check_protected(folder, &folder.metadata().map_err(failed)?)?;
    }
    let mut file = File::open(&real_path).map_err(failed)?;
    check_protected(path, &file.metadata().map_err(failed)?)?;
    let mut text = String::new();
    file.read_to_string(&mut text).map_err(failed)?;
    Ok(text)
}

/// Refuses a file or a folder that others than its owner can write
fn check_protected(path: &Path, metadata: &Metadata) -> Result<(), ClientsError> {
    if metadata.permissions().mode() & WRITABLE_BY_OTHERS != 0 {
        return Err(ClientsError::WritableByOthers(path.display().to_string()));
    }
    Ok(())
}

/// The folder that the file is in
fn get_folder(file: &Path) -> &Path {
    match file.parent() {
        Some(folder) if folder != Path::new("") => folder,
        _ => Path::new("."),
    }
}

/// Whether the text can name a client: not empty, and safe in a log and in a user's id
fn is_name(text: &str) -> bool {
    let is_safe = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    !text.is_empty() && text.len() <= MAX_NAME_LENGTH && text.chars().all(is_safe)
}

/// Reads a TOML date and time, which must say its offset from UTC
// serde's own signature: `'de` is how long the text being read lives
fn read_time<'de, D: Deserializer<'de>>(deserializer: D) -> Result<DateTime<Utc>, D::Error> {
    let written = toml::value::Datetime::deserialize(deserializer)?.to_string();
    match DateTime::parse_from_rfc3339(&written) {
        Ok(time) => Ok(time.with_timezone(&Utc)),
        Err(_) => Err(serde::de::Error::custom(format!(
            "'{written}' is not a time like 2027-06-30T00:00:00Z"
        ))),
    }
}
