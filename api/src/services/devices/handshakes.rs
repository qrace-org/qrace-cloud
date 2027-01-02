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

//! Who opens a WebSocket.

use std::collections::HashMap;
use std::sync::Mutex;

use axum::http::HeaderMap;
use chrono::Utc;

use crate::services::devices::keys::DeviceKey;
use crate::services::devices::links::RunnerKey;

/// How long a signature is taken, in seconds, and so how long its id is remembered.
const MAX_AGE: f64 = 300.0;
/// How far a runner's clock may be ahead, in seconds.
const MAX_LEAD: f64 = 30.0;

/// Tells whether it is a device's runner that opens a WebSocket, by its signature, which it may use once.
#[derive(Debug, Default)]
pub struct Handshakes {
    /// The ids that were used, and the times of their signatures.
    used: Mutex<HashMap<String, f64>>,
}

impl Handshakes {
    /// Whether these headers were signed with the key of a device, lately, and are shown for the first time.
    #[must_use]
    pub fn is_from(&self, device: &str, key: &DeviceKey, headers: &HeaderMap) -> bool {
        let read = |name: &str| headers.get(name)?.to_str().ok();
        let (Some(name), Some(id), Some(timestamp), Some(signature)) = (
            read("x-id"),
            read("x-request-id"),
            read("x-timestamp"),
            read("x-signature"),
        ) else {
            return false;
        };
        let Ok(signed_at) = timestamp.parse::<f64>() else {
            return false;
        };
        let now = Utc::now().timestamp_micros() as f64 / 1e6;
        name == device
            && (-MAX_LEAD..MAX_AGE).contains(&(now - signed_at))
            && key.verify(&format!("{name}-{id}-{timestamp}"), signature)
            && self.use_once(&format!("{name}-{id}"), signed_at, now)
    }

    /// The public key that the runner encrypts jobs with, as the headers of its link tell it, if it has signed that as well. An older
    /// runner tells none.
    #[must_use]
    pub fn find_runner(device: &str, key: &DeviceKey, headers: &HeaderMap) -> Option<RunnerKey> {
        let read = |name: &str| headers.get(name)?.to_str().ok();
        let public = read("x-qrace-job-key")?;
        let (id, timestamp) = (read("x-request-id")?, read("x-timestamp")?);
        let message = format!("{device}-{id}-{timestamp}-{public}");
        if !key.verify(&message, read("x-qrace-job-key-signature")?) {
            tracing::warn!("the runner of {device} did not sign its key for jobs");
            return None;
        }
        Some(RunnerKey {
            public: public.to_owned().into(),
            fingerprint: key.fingerprint(),
        })
    }

    /// Whether a signed id is new, which is noted until its signature is too old to be of use.
    fn use_once(&self, id: &str, signed_at: f64, now: f64) -> bool {
        let mut used = self.used.lock().expect("no holder of the lock panics");
        used.retain(|_, signed_at| now - *signed_at < MAX_AGE);
        used.insert(id.to_owned(), signed_at).is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::devices::keys::CloudKey;

    /// The two halves of the key of a device, which is made once for all tests.
    fn make_key() -> &'static (CloudKey, DeviceKey) {
        static KEYS: std::sync::OnceLock<(CloudKey, DeviceKey)> = std::sync::OnceLock::new();
        KEYS.get_or_init(|| {
            let folder = tempfile::tempdir().unwrap();
            let private = CloudKey::read_or_make(&folder.path().join("key.pem")).unwrap();
            let public = DeviceKey::parse(private.public_pem()).unwrap();
            (private, public)
        })
    }

    fn sign(key: &CloudKey, id: &str, age: f64) -> HeaderMap {
        let timestamp = format!("{:.6}", Utc::now().timestamp_micros() as f64 / 1e6 - age);
        let signature = key.sign(&format!("loke-{id}-{timestamp}"));
        let mut headers = HeaderMap::new();
        headers.insert("x-id", "loke".parse().unwrap());
        headers.insert("x-request-id", id.parse().unwrap());
        headers.insert("x-timestamp", timestamp.parse().unwrap());
        headers.insert("x-signature", signature.parse().unwrap());
        headers
    }

    #[test]
    fn a_signature_is_taken_once_and_for_its_own_device() {
        let (private, public) = make_key();
        let handshakes = Handshakes::default();
        let headers = sign(private, "1", 0.0);

        assert!(!handshakes.is_from("thor", public, &headers));
        assert!(handshakes.is_from("loke", public, &headers));
        assert!(!handshakes.is_from("loke", public, &headers));
    }

    #[test]
    fn a_signature_that_is_old_early_or_changed_is_refused() {
        let (private, public) = make_key();
        let handshakes = Handshakes::default();
        let mut changed = sign(private, "3", 0.0);
        changed.insert("x-request-id", "4".parse().unwrap());

        for headers in [
            sign(private, "1", 301.0),
            sign(private, "2", -40.0),
            changed,
            HeaderMap::new(),
        ] {
            assert!(!handshakes.is_from("loke", public, &headers), "{headers:?}");
        }
    }
}
