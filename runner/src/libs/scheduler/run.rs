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

//! The loop a worker runs: its devices' work in turn, and a wait for a wake-up when none has
//! any

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::sync::Notify;

use crate::libs::scheduler::wakeups::WakeUpListener;
use crate::libs::scheduler::{Limits, WorkerDeadline};

/// The work of a worker's devices, which the scheduler runs
// a trait, so that this lib need not know of jobs: the worker implements it. `+ Send` lets the
// runtime move the waiting work between its threads
pub trait Work {
    type Error;

    /// The folders of the devices' wake-ups, and the kinds of worker it is woken as
    fn wakeups(&self) -> (Vec<PathBuf>, Vec<&'static str>);

    /// How many devices it has
    fn device_count(&self) -> usize;

    /// Runs the next of the device's work; whether there was any
    fn run_next(
        &mut self,
        device: usize,
        limits: &mut Limits,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// The seconds to wait for a wake-up before looking again
    fn wait_seconds(&self) -> impl Future<Output = Result<f64, Self::Error>> + Send;
}

/// Why the scheduler could not go on
#[derive(Debug, thiserror::Error)]
pub enum RunError<E> {
    #[error(transparent)]
    Work(E),
    #[error("cannot listen for wake-ups: {0}")]
    WakeUps(std::io::Error),
}

/// What a run came to
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunOutcome {
    /// whether it ran anything
    pub has_run: bool,
    /// whether a step past its time limit would not end, so the process is to stop
    pub is_stuck: bool,
}

/// Stops a running scheduler after the work under way
#[derive(Debug, Clone, Default)]
pub struct StopHandle {
    // the clones share these (`Arc`): whoever holds one can stop the scheduler
    is_stopped: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl StopHandle {
    /// Ends the run after the work under way
    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::SeqCst);
        // a permit, so that the wait under way, or else the next, ends
        self.notify.notify_one();
    }

    /// Whether [`Self::stop`] was called
    fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::SeqCst)
    }
}

/// Runs a worker's work, taking its devices in turn
#[derive(Debug, Default)]
pub struct Scheduler {
    limits: Limits,
    stop: StopHandle,
    // the device a pass starts from, the one after that which last ran something
    next_device: usize,
}

impl Scheduler {
    /// A scheduler that sets the deadline, if given one, for each step
    pub fn new(deadline: Option<WorkerDeadline>) -> Self {
        Self {
            limits: Limits::new(deadline),
            ..Self::default()
        }
    }

    /// What stops this scheduler
    pub fn stop_handle(&self) -> StopHandle {
        self.stop.clone()
    }

    /// Runs what is due until stopped, or, in a burst, until nothing is; at most `max_runs`
    /// pieces of work
    pub async fn run<W: Work>(
        &mut self,
        work: &mut W,
        is_burst: bool,
        max_runs: Option<usize>,
    ) -> Result<RunOutcome, RunError<W::Error>> {
        // a burst never waits, so listens for nothing
        let listener = if is_burst {
            None
        } else {
            Some(open_listener(work)?)
        };
        let mut run_count = 0;
        while !self.stop.is_stopped() && !self.limits.is_stuck() {
            if let Some(most) = max_runs
                && run_count >= most
            {
                break;
            }
            if self.run_one(work).await? {
                run_count += 1;
                continue;
            }
            let Some(listener) = &listener else {
                break;
            };
            self.wait_for_work(work, listener).await?;
        }
        Ok(RunOutcome {
            has_run: run_count > 0,
            is_stuck: self.limits.is_stuck(),
        })
    }

    /// Runs one piece of work of the first device in turn that has any; whether one had
    async fn run_one<W: Work>(&mut self, work: &mut W) -> Result<bool, RunError<W::Error>> {
        let devices = work.device_count();
        for offset in 0..devices {
            let index = (self.next_device + offset) % devices;
            let has_run = work
                .run_next(index, &mut self.limits)
                .await
                .map_err(RunError::Work)?;
            if has_run {
                self.next_device = index + 1;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Waits until woken, stopped, or it is time to look again
    async fn wait_for_work<W: Work>(
        &mut self,
        work: &mut W,
        listener: &WakeUpListener,
    ) -> Result<(), RunError<W::Error>> {
        let seconds = work.wait_seconds().await.map_err(RunError::Work)?;
        self.limits.allow(seconds);
        let wait = Duration::try_from_secs_f64(seconds.max(0.0))
            .unwrap_or(Duration::from_secs(u32::MAX.into()));
        listener.wait(wait, &self.stop.notify).await;
        Ok(())
    }
}

/// Listens for the wake-ups of the work's devices
fn open_listener<W: Work>(work: &W) -> Result<WakeUpListener, RunError<W::Error>> {
    let (folders, kinds) = work.wakeups();
    WakeUpListener::new(folders.iter().map(|folder| folder.as_path()), &kinds)
        .map_err(RunError::WakeUps)
}
