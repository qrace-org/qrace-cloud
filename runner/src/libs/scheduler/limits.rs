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

//! The time limits of a worker's steps, and the deadline that tells the process that started
//! the worker whether it is stuck

use std::time::Duration;

use crate::libs::scheduler::WorkerDeadline;

/// What a worker may take past the time its step is allowed before the process that started
/// it takes it to be stuck
const DEADLINE_MARGIN_SECONDS: f64 = 60.0;
/// How long a step past its time limit is given to end before the worker gives up on it
const STUCK_GRACE: Duration = Duration::from_secs(5);

/// The deadline a worker sets for each step, and whether a step past its limit would not end
#[derive(Debug, Default)]
pub struct Limits {
    deadline: Option<WorkerDeadline>,
    is_stuck: bool,
}

impl Limits {
    /// Limits whose deadline, if any, is set as steps are allowed
    pub fn new(deadline: Option<WorkerDeadline>) -> Self {
        Self {
            deadline,
            is_stuck: false,
        }
    }

    /// Sets the deadline the seconds from now, and a margin
    pub fn allow(&self, seconds: f64) {
        if let Some(deadline) = &self.deadline {
            deadline.set_in(seconds + DEADLINE_MARGIN_SECONDS);
        }
    }

    /// Whether a step ran past its limit and would not end
    pub fn is_stuck(&self) -> bool {
        self.is_stuck
    }

    /// Runs the task for at most the seconds, 0 for no limit, allowing `extra` seconds past
    /// them; none once it has run past them. A task that keeps its thread busy all the same,
    /// which `free` waits for, leaves the worker stuck.
    // generic over what the task returns (`T`), and over the future (`F`) of `free`, which is
    // only called if the task runs past its time
    pub async fn run<T, F: Future<Output = ()>>(
        &mut self,
        seconds: i64,
        extra: f64,
        task: impl Future<Output = T>,
        free: impl FnOnce() -> F,
    ) -> Option<T> {
        if seconds <= 0 {
            self.allow(f64::INFINITY);
            return Some(task.await);
        }
        let seconds = Duration::from_secs(seconds.unsigned_abs());
        self.allow(seconds.as_secs_f64() + extra);
        match tokio::time::timeout(seconds, task).await {
            Ok(value) => Some(value),
            Err(_) => {
                self.wait_to_be_freed(free()).await;
                None
            }
        }
    }

    /// Waits a while for the thread of a task past its time to be free, and marks the worker
    /// stuck if it is not
    async fn wait_to_be_freed(&mut self, freed: impl Future<Output = ()>) {
        if tokio::time::timeout(STUCK_GRACE, freed).await.is_err() {
            self.is_stuck = true;
        }
    }
}
