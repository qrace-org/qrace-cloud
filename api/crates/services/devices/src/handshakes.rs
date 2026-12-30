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

use crate::keys::DeviceKey;

/// How long a signature is taken, in seconds, and so how long its id is remembered.
const MAX_AGE: f64 = 300.0;
/// How far a backend's clock may be ahead, in seconds.
const MAX_LEAD: f64 = 30.0;

/// Tells whether it is a device's backend that opens a WebSocket, by its signature, which it may use once.
#[derive(Debug)]
pub struct Handshakes {
    keys: HashMap<String, DeviceKey>,
    /// The ids that were used, and the times of their signatures.
    used: Mutex<HashMap<String, f64>>,
}

impl Handshakes {
    /// Verifies with these keys, by the names of the devices.
    #[must_use]
    pub fn new(keys: HashMap<String, DeviceKey>) -> Self {
        Self {
            keys,
            used: Mutex::default(),
        }
    }

    /// Whether these headers were signed by the backend of a device, lately, and are shown for the first time.
    #[must_use]
    pub fn is_from(&self, device: &str, headers: &HeaderMap) -> bool {
        let read = |name: &str| headers.get(name)?.to_str().ok();
        let (Some(name), Some(id), Some(timestamp), Some(signature)) = (
            read("x-id"),
            read("x-request-id"),
            read("x-timestamp"),
            read("x-signature"),
        ) else {
            return false;
        };
        let (Some(key), Ok(signed_at)) = (self.keys.get(device), timestamp.parse::<f64>()) else {
            return false;
        };
        let now = Utc::now().timestamp_micros() as f64 / 1e6;
        name == device
            && (-MAX_LEAD..MAX_AGE).contains(&(now - signed_at))
            && key.verify(&format!("{name}-{id}-{timestamp}"), signature)
            && self.use_once(&format!("{name}-{id}"), signed_at, now)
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
    use crate::keys::CloudKey;

    /// A device named `loke`, whose key is made once for all tests.
    fn make_loke() -> (CloudKey, Handshakes) {
        static PEMS: std::sync::OnceLock<(CloudKey, DeviceKey)> = std::sync::OnceLock::new();
        let (private, public) = PEMS.get_or_init(|| {
            let folder = tempfile::tempdir().unwrap();
            let private = CloudKey::read_or_make(&folder.path().join("key.pem")).unwrap();
            let file = folder.path().join("public.pem");
            std::fs::write(&file, private.public_pem()).unwrap();
            (private, DeviceKey::read(&file).unwrap())
        });
        let keys = HashMap::from(["loke", "thor"].map(|name| (name.to_owned(), public.clone())));
        (private.clone(), Handshakes::new(keys))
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
        let (key, handshakes) = make_loke();
        let headers = sign(&key, "1", 0.0);

        assert!(!handshakes.is_from("thor", &headers));
        assert!(!handshakes.is_from("nobody", &headers));
        assert!(handshakes.is_from("loke", &headers));
        assert!(!handshakes.is_from("loke", &headers));
    }

    #[test]
    fn a_signature_that_is_old_early_or_changed_is_refused() {
        let (key, handshakes) = make_loke();
        let mut changed = sign(&key, "3", 0.0);
        changed.insert("x-request-id", "4".parse().unwrap());

        for headers in [
            sign(&key, "1", 301.0),
            sign(&key, "2", -40.0),
            changed,
            HeaderMap::new(),
        ] {
            assert!(!handshakes.is_from("loke", &headers), "{headers:?}");
        }
    }
}
