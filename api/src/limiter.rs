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

//! How often one may ask.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const MINUTE: Duration = Duration::from_secs(60);

/// Counts what each one asks for, minute by minute.
#[derive(Debug)]
pub struct Limiter<Key> {
    max_per_minute: u32,
    minute: Mutex<Minute<Key>>,
}

/// Lets each one do something once at a time.
#[derive(Debug, Default)]
pub struct Turns {
    taken: Mutex<HashSet<String>>,
}

/// The turn of one, which ends when it is dropped.
#[derive(Debug)]
pub struct Turn<'a> {
    turns: &'a Turns,
    who: String,
}

/// What was asked for in one minute.
#[derive(Debug)]
struct Minute<Key> {
    began: Instant,
    counts: HashMap<Key, u32>,
}

impl<Key: Eq + Hash> Limiter<Key> {
    /// A limiter that lets each one ask this often in a minute.
    pub fn new(max_per_minute: u32) -> Self {
        let minute = Minute {
            began: Instant::now(),
            counts: HashMap::new(),
        };
        Self {
            max_per_minute,
            minute: Mutex::new(minute),
        }
    }

    /// Counts one more, at a time.
    ///
    /// # Errors
    ///
    /// Gives how long to wait, if that is more than the limit.
    pub fn count(&self, key: Key, now: Instant) -> Result<(), Duration> {
        // A thread that panicked while it counted has left a count that is still right.
        let mut minute = self.minute.lock().unwrap_or_else(PoisonError::into_inner);
        let age = now.saturating_duration_since(minute.began);
        if age >= MINUTE {
            // Forgets everyone, so that the counts of those who have gone take no memory.
            *minute = Minute {
                began: now,
                counts: HashMap::new(),
            };
        }
        let count = minute.counts.entry(key).or_default();
        if *count >= self.max_per_minute {
            return Err(MINUTE.saturating_sub(age));
        }
        *count += 1;
        Ok(())
    }
}

impl Turns {
    /// Takes the turn of one. There is none if they have it already.
    pub fn take(&self, who: &str) -> Option<Turn<'_>> {
        let mut taken = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
        taken.insert(who.to_owned()).then(|| Turn {
            turns: self,
            who: who.to_owned(),
        })
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let taken = self.turns.taken.lock();
        taken
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.who);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_who_asks_too_often_waits_until_the_minute_is_over() {
        let limiter = Limiter::new(2);
        let start = Instant::now();
        let later = start + Duration::from_secs(45);

        assert!(limiter.count("a", start).is_ok());
        assert!(limiter.count("a", start).is_ok());
        assert!(limiter.count("a", later).unwrap_err() <= Duration::from_secs(15));
        assert!(limiter.count("b", later).is_ok());
        assert!(limiter.count("a", start + MINUTE * 2).is_ok());
    }

    #[test]
    fn one_has_one_turn_at_a_time() {
        let turns = Turns::default();

        let first = turns.take("a");
        assert!(first.is_some());
        assert!(turns.take("a").is_none());
        assert!(turns.take("b").is_some());
        drop(first);
        assert!(turns.take("a").is_some());
    }
}
