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

//! The checks of circuits, which few may ask for at once

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Semaphore;

use crate::libs::circuits::{CircuitPool, PoolError};

/// How many checks may be made or wait at once
const MAX_CHECKS: usize = 8;
/// How long a check may take by itself. One of a million operations takes some four seconds
const MAX_CHECK_TIME: Duration = Duration::from_secs(10);
/// How long a check may take with its wait for others: a cloud waits for 20 seconds
const MAX_WAIT: Duration = Duration::from_secs(15);

/// One thread that checks circuits, so that uploads do not wait for it, and those who wait for it
pub(crate) struct Checks {
    pool: CircuitPool,
    places: Arc<Semaphore>,
}

impl Checks {
    /// Starts the thread
    pub(crate) fn start() -> std::io::Result<Self> {
        Ok(Self {
            pool: CircuitPool::new(1)?,
            places: Arc::new(Semaphore::new(MAX_CHECKS)),
        })
    }

    /// Makes a check in its turn, or gives none if there are too many others. The check is given
    /// what says whether it is to go on: not once it took too long, or nobody waits for it
    pub(crate) async fn run<T: Send + 'static>(
        &self,
        check: impl FnOnce(&dyn Fn() -> bool) -> T + Send + 'static,
    ) -> Result<Option<T>, PoolError> {
        let Ok(place) = Arc::clone(&self.places).try_acquire_owned() else {
            return Ok(None);
        };
        let waiting = Arc::new(());
        let waiter = Arc::downgrade(&waiting);
        // they may be of an encrypted project, which a check does not tell
        let made = self.pool.run_quietly_if(true, move || {
            let _place = place;
            let began = Instant::now();
            check(&|| waiter.strong_count() > 0 && began.elapsed() < MAX_CHECK_TIME)
        });
        let made = tokio::time::timeout(MAX_WAIT, made).await;
        drop(waiting);
        made.ok().transpose()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, mpsc};

    use futures_util::future::{join, join_all};

    use super::*;

    #[tokio::test]
    async fn few_checks_are_made_or_wait_at_once() {
        let checks = Checks::start().unwrap();
        let (release, held) = mpsc::channel::<()>();
        let held = Arc::new(Mutex::new(held));
        let first = (0..MAX_CHECKS).map(|_| {
            let held = Arc::clone(&held);
            checks.run(move |_| held.lock().unwrap().recv().is_err())
        });
        let last = async {
            let last = checks.run(|_| ()).await;
            drop(release);
            last
        };

        let (first, last) = join(join_all(first), last).await;
        let after = checks.run(|_| ()).await;

        assert!(first.iter().all(|one| *one == Ok(Some(true))), "{first:?}");
        assert_eq!(last, Ok(None));
        assert_eq!(after, Ok(Some(())));
    }

    #[tokio::test]
    async fn what_a_check_panics_with_is_not_told() {
        let checks = Checks::start().unwrap();

        let error = checks.run(|_| panic!("bartimaeus")).await.unwrap_err();

        assert!(!error.to_string().contains("bartimaeus"), "{error}");
    }

    #[tokio::test]
    async fn a_check_that_nobody_waits_for_is_told_so() {
        let checks = Checks::start().unwrap();
        let (ended, end) = mpsc::channel();
        let check = checks.run(move |is_wanted| {
            while is_wanted() {
                std::thread::sleep(Duration::from_millis(1));
            }
            ended.send(()).unwrap();
        });

        let given_up = tokio::time::timeout(Duration::from_millis(20), check).await;

        assert!(given_up.is_err());
        end.recv().unwrap();
    }
}
