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

//! How a computer becomes the runner of a device: with a token that works once, and a key of its own.

use chrono::{DateTime, TimeDelta, Utc};
use serde::Deserialize;
use sqlx::{Any, Transaction};
use utoipa::ToSchema;

use crate::libs::db::time::to_millis;
use crate::services::accounts::{generate_secret, hash_secret};
use crate::services::devices::error::DeviceError;
use crate::services::devices::keys::DeviceKey;
use crate::services::devices::store::Devices;

const TOKEN_LIFETIME: TimeDelta = TimeDelta::minutes(30);
/// What every token begins with. The name of the device follows, a dot and the secret.
const TOKEN_PREFIX: &str = "qrace_reg_";
const MAX_NAME_LENGTH: usize = 64;
/// Where devices connect, below the address of all devices.
const RESERVED_NAMES: [&str; 2] = ["links", "ws"];

/// A token with which a computer may become the runner of a device, once.
#[derive(Debug, Clone)]
pub struct RegistrationToken {
    /// The name of the device.
    pub device: String,
    /// What the runner is to show. It is not kept.
    pub secret: String,
    pub expires_at: DateTime<Utc>,
}

/// What a computer sends to become the runner of a device.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    /// The token that an administrator made.
    pub token: String,
    /// The runner's own key, in PEM.
    pub public_key: String,
    /// The signature with its private half, in base64, of
    /// `register|<token>|<fingerprint of the runner's key>|<fingerprint of the cloud's key>`.
    pub signature: String,
}

impl Devices {
    /// Makes a token for a device that the cloud does not have yet. `made_by` is the id of an administrator, or none for the
    /// operator.
    ///
    /// # Errors
    ///
    /// Fails if the name does not fit, if there is a device of that name, or if there are still jobs of one that was deleted.
    pub async fn offer_new(
        &self,
        name: &str,
        made_by: Option<&str>,
    ) -> Result<RegistrationToken, DeviceError> {
        check_name(name)?;
        let mut transaction = self.db().begin().await?;
        if has_device(&mut transaction, name).await? {
            return Err(DeviceError::Conflict(format!("{name} is there already")));
        }
        if has_jobs(&mut transaction, name).await? {
            return Err(DeviceError::Conflict(format!(
                "there are jobs of a deleted {name}, which this one would take over: choose another name"
            )));
        }
        let token = keep_new_token(&mut transaction, name, made_by).await?;
        transaction.commit().await?;
        Ok(token)
    }

    /// Makes a token for another computer to take the place of a device's runner. That one goes on until the token is used.
    ///
    /// # Errors
    ///
    /// Fails if there is no such device.
    pub async fn offer_again(
        &self,
        name: &str,
        made_by: &str,
    ) -> Result<RegistrationToken, DeviceError> {
        let mut transaction = self.db().begin().await?;
        // Changes nothing, but whoever deletes the device waits until the token is there to be deleted too.
        let locked = sqlx::query("UPDATE devices SET name = name WHERE name = $1")
            .bind(name)
            .execute(&mut *transaction)
            .await?;
        if locked.rows_affected() == 0 {
            return Err(DeviceError::NotFound("device"));
        }
        let token = keep_new_token(&mut transaction, name, Some(made_by)).await?;
        transaction.commit().await?;
        Ok(token)
    }

    /// Makes a computer the runner of the device that its token is for, and gives the name of the device. The runner before
    /// it gets in no more, and loses its connections.
    ///
    /// # Errors
    ///
    /// Fails if the token is of no use, or if the computer does not show that the key is its own.
    pub async fn register(
        &self,
        registration: &Registration,
        cloud_fingerprint: &str,
    ) -> Result<String, DeviceError> {
        let key = verify_key(registration, cloud_fingerprint)?;
        let mut transaction = self.db().begin().await?;
        let name = use_token(&mut transaction, &registration.token).await?;
        keep_key(&mut transaction, &name, &key).await?;
        transaction.commit().await?;
        self.revoke(&name);
        self.tell_of(&name);
        Ok(name)
    }

    /// Deletes a device, whose runner gets in no more and loses its connections. Its jobs stay.
    ///
    /// # Errors
    ///
    /// Fails if there is no such device.
    pub async fn delete(&self, name: &str) -> Result<(), DeviceError> {
        let mut transaction = self.db().begin().await?;
        let deleted = sqlx::query("DELETE FROM devices WHERE name = $1")
            .bind(name)
            .execute(&mut *transaction)
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(DeviceError::NotFound("device"));
        }
        sqlx::query("DELETE FROM registration_tokens WHERE device = $1")
            .bind(name)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        self.revoke(name);
        self.tell_of(name);
        Ok(())
    }
}

/// Refuses a name that does not fit into an address, or into the name of a service.
fn check_name(name: &str) -> Result<(), DeviceError> {
    if RESERVED_NAMES.contains(&name) {
        return Err(DeviceError::Invalid(format!(
            "{name} is no name for a device"
        )));
    }
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
    if (1..=MAX_NAME_LENGTH).contains(&name.len()) && name.chars().all(is_plain) {
        return Ok(());
    }
    Err(DeviceError::Invalid(format!(
        "a name has up to {MAX_NAME_LENGTH} of a-z, A-Z, 0-9, - and _"
    )))
}

async fn has_device(
    transaction: &mut Transaction<'static, Any>,
    name: &str,
) -> Result<bool, DeviceError> {
    let device = sqlx::query("SELECT 1 FROM devices WHERE name = $1").bind(name);
    Ok(device.fetch_optional(&mut **transaction).await?.is_some())
}

async fn has_jobs(
    transaction: &mut Transaction<'static, Any>,
    device: &str,
) -> Result<bool, DeviceError> {
    let job = sqlx::query("SELECT 1 FROM jobs WHERE device = $1 LIMIT 1").bind(device);
    Ok(job.fetch_optional(&mut **transaction).await?.is_some())
}

/// Makes a token for a device, in place of those before it, and keeps its hash.
async fn keep_new_token(
    transaction: &mut Transaction<'static, Any>,
    device: &str,
    made_by: Option<&str>,
) -> Result<RegistrationToken, DeviceError> {
    let now = Utc::now();
    let token = RegistrationToken {
        device: device.to_owned(),
        secret: format!("{TOKEN_PREFIX}{device}.{}", generate_secret()),
        expires_at: now + TOKEN_LIFETIME,
    };
    sqlx::query("DELETE FROM registration_tokens WHERE expires_at <= $1")
        .bind(to_millis(now))
        .execute(&mut **transaction)
        .await?;
    sqlx::query(
        "INSERT INTO registration_tokens (hash, device, made_by, expires_at) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (device) DO UPDATE \
         SET hash = excluded.hash, made_by = excluded.made_by, expires_at = excluded.expires_at",
    )
    .bind(hash_secret(&token.secret))
    .bind(device)
    .bind(made_by)
    .bind(to_millis(token.expires_at))
    .execute(&mut **transaction)
    .await?;
    Ok(token)
}

/// Gives the key of a computer that wants to register, once its signature shows that it has the private half.
fn verify_key(
    registration: &Registration,
    cloud_fingerprint: &str,
) -> Result<DeviceKey, DeviceError> {
    let key = DeviceKey::parse(&registration.public_key)
        .map_err(|error| DeviceError::Invalid(format!("the public key: {error}")))?;
    let token = &registration.token;
    let message = format!("register|{token}|{}|{cloud_fingerprint}", key.fingerprint());
    if !key.verify(&message, &registration.signature) {
        return Err(DeviceError::Invalid(
            "the signature is not of this token, this key and this cloud".to_owned(),
        ));
    }
    Ok(key)
}

/// Takes a token out of the database, and gives its device. It is of no use once its maker is no administrator any more.
async fn use_token(
    transaction: &mut Transaction<'static, Any>,
    token: &str,
) -> Result<String, DeviceError> {
    sqlx::query_scalar(
        "DELETE FROM registration_tokens WHERE hash = $1 AND expires_at > $2 \
         AND (made_by IS NULL OR made_by IN (SELECT id FROM users WHERE is_admin = 1 AND is_active = 1)) \
         RETURNING device",
    )
    .bind(hash_secret(token))
    .bind(to_millis(Utc::now()))
    .fetch_optional(&mut **transaction)
    .await?
    .ok_or(DeviceError::TokenRefused)
}

/// Keeps the key of a device's runner, in place of the one before it. The device is new if there was none.
async fn keep_key(
    transaction: &mut Transaction<'static, Any>,
    name: &str,
    key: &DeviceKey,
) -> Result<(), DeviceError> {
    sqlx::query(
        "INSERT INTO devices (name, public_key, registered_at) VALUES ($1, $2, $3) \
         ON CONFLICT (name) DO UPDATE SET public_key = excluded.public_key, registered_at = excluded.registered_at",
    )
    .bind(name)
    .bind(key.to_pem())
    .bind(to_millis(Utc::now()))
    .execute(&mut **transaction)
    .await?;
    Ok(())
}
