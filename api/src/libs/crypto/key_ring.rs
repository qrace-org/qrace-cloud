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

//! Keys that follow each other.

use zeroize::Zeroizing;

use super::key::{Key, NotOpened};

/// The keys that something was encrypted with in the course of time. The last one encrypts, and each opens what it did.
#[derive(Debug, Clone)]
pub struct KeyRing {
    /// By generation, from 1.
    keys: Vec<Key>,
}

impl KeyRing {
    /// A ring with one key.
    #[must_use]
    pub fn new(key: Key) -> Self {
        Self { keys: vec![key] }
    }

    /// Opens the ring with its last key. Those before it are encrypted with the next one each, as [`KeyRing::renew`] gives them,
    /// the oldest first.
    ///
    /// # Errors
    ///
    /// Fails if one of them is not the one before the next.
    pub fn open_with(last: Key, older: &[String], label: &str) -> Result<Self, NotOpened> {
        let mut keys = vec![last];
        for (index, sealed) in older.iter().enumerate().rev() {
            let next = keys.last().expect("it has the last one");
            let key = next.open_key(sealed, &label_key(label, index + 1))?;
            keys.push(key);
        }
        keys.reverse();
        Ok(Self { keys })
    }

    /// Adds another key, and gives the one before it, encrypted with that.
    #[must_use]
    pub fn renew(&mut self, label: &str) -> String {
        let next = Key::generate();
        let sealed = next.seal_key(self.last(), &label_key(label, self.generation()));
        self.keys.push(next);
        sealed
    }

    /// The key that encrypts.
    #[must_use]
    pub fn last(&self) -> &Key {
        self.keys.last().expect("a ring has a key")
    }

    /// How many keys there have been.
    #[must_use]
    pub fn generation(&self) -> usize {
        self.keys.len()
    }

    /// Whether a key was the one of a generation.
    #[must_use]
    pub fn has(&self, generation: usize, key: &Key) -> bool {
        let found = generation.checked_sub(1).and_then(|i| self.keys.get(i));
        found.is_some_and(|found| found == key)
    }

    /// Encrypts something with the last key, as [`Key::seal`] does, and notes which one that is.
    #[must_use]
    pub fn seal(&self, content: &[u8], label: &str) -> String {
        let sealed = self.last().seal(content, label);
        format!("{}.{sealed}", self.generation())
    }

    /// Opens what was encrypted with any key of the ring.
    ///
    /// # Errors
    ///
    /// Fails if the key or the label is another, or if it has changed since.
    pub fn open(&self, sealed: &str, label: &str) -> Result<Zeroizing<Vec<u8>>, NotOpened> {
        let generation = read_generation(sealed).ok_or(NotOpened)?;
        let key = self.keys.get(generation - 1).ok_or(NotOpened)?;
        let (_, sealed) = sealed.split_once('.').ok_or(NotOpened)?;
        key.open(sealed, label)
    }

    /// Encrypts another key with the last one, as [`KeyRing::seal`] does.
    #[must_use]
    pub fn seal_key(&self, key: &Key, label: &str) -> String {
        self.seal(key.as_bytes(), label)
    }

    /// Opens a key that was encrypted with [`KeyRing::seal_key`].
    ///
    /// # Errors
    ///
    /// Fails as [`KeyRing::open`] does.
    pub fn open_key(&self, sealed: &str, label: &str) -> Result<Key, NotOpened> {
        Key::read(&self.open(sealed, label)?)
    }

    /// Whether something was encrypted with a key that came after those of the ring.
    #[must_use]
    pub fn is_behind(&self, sealed: &str) -> bool {
        read_generation(sealed).is_some_and(|generation| generation > self.generation())
    }
}

/// Which key something is encrypted with.
fn read_generation(sealed: &str) -> Option<usize> {
    let (generation, _) = sealed.split_once('.')?;
    generation.parse().ok().filter(|generation| *generation > 0)
}

fn label_key(label: &str, generation: usize) -> String {
    format!("key {generation} of {label}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_opens_what_each_of_its_keys_encrypted() {
        let mut ring = KeyRing::new(Key::generate());
        let first = ring.clone();
        let old = ring.seal(b"bell", "a name");
        let older = [ring.renew("a project"), ring.renew("a project")];
        let new = ring.seal(b"ghz", "a name");

        let opened = KeyRing::open_with(ring.last().clone(), &older, "a project").unwrap();

        assert_eq!(opened.generation(), 3);
        assert_eq!(*opened.open(&old, "a name").unwrap(), b"bell");
        assert_eq!(*opened.open(&new, "a name").unwrap(), b"ghz");
        assert!(opened.has(1, first.last()) && !opened.has(2, first.last()));
        assert!(first.open(&new, "a name").is_err() && first.is_behind(&new));
        assert!(!opened.is_behind(&new));
    }

    #[test]
    fn a_ring_is_not_opened_with_a_key_that_is_no_successor() {
        let mut ring = KeyRing::new(Key::generate());
        let older = [ring.renew("a project")];

        for (key, label) in [(Key::generate(), "a project"), (ring.last().clone(), "b")] {
            assert!(KeyRing::open_with(key, &older, label).is_err());
        }
    }
}
