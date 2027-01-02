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

//! The threads circuit work runs on, apart from the async runtime's: their stacks are large
//! enough for the deepest program qrace-control takes, and there are only so many at a time

use std::any::Any;
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::thread;

use tokio::sync::oneshot;

/// qrace-control converts the deepest program it takes within 256 KiB of stack in a release build
/// and 1 MiB in a debug one; the parser and compiler are given far more
pub const STACK_SIZE: usize = 8 << 20;

thread_local! {
    /// Whether what panics on this thread is not to be told
    static IS_QUIET: Cell<bool> = const { Cell::new(false) };
}

/// Sets, once for the process, what tells of a panic
static QUIET_HOOK: Once = Once::new();

/// A piece of work for a thread
// `Box<dyn FnOnce>`: any closure, run once; `Send`: it moves to another thread
type Task = Box<dyn FnOnce() + Send>;

/// Why a task gave no result
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PoolError {
    #[error("circuit work panicked: {0}")]
    Panicked(String),
    #[error("the circuit threads are gone")]
    Closed,
}

/// Threads that run circuit work, one task each at a time; more tasks wait in turn
#[derive(Debug, Clone)]
pub struct CircuitPool {
    tasks: Sender<Task>,
}

impl CircuitPool {
    /// A pool of so many threads, one at least
    pub fn new(threads: usize) -> std::io::Result<Self> {
        let (tasks, queue) = mpsc::channel::<Task>();
        // the threads share the one receiving end: `Arc` for each to hold it, `Mutex` for one
        // at a time to take from it
        let queue = Arc::new(Mutex::new(queue));
        for index in 0..threads.max(1) {
            start_thread(index, queue.clone())?;
        }
        Ok(Self { tasks })
    }

    /// Runs the task on a thread of the pool, and waits for its result without holding up the
    /// async runtime
    // `Send + 'static`: the task and its result move to another thread, which may outlive the
    // caller, so they borrow nothing of its
    pub async fn run<T: Send + 'static>(
        &self,
        task: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, PoolError> {
        let (sender, receiver) = oneshot::channel();
        self.queue_task(task, move |result| {
            // the caller may have stopped waiting
            let _ = sender.send(result);
        })?;
        receiver.await.map_err(|_| PoolError::Closed)?
    }

    /// Runs the task as [`CircuitPool::run`] does. If it has to be quiet, as the circuits are encrypted wherever they
    /// are kept, a panic is told without its message, which may quote them
    pub async fn run_quietly_if<T: Send + 'static>(
        &self,
        should_be_quiet: bool,
        task: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, PoolError> {
        if !should_be_quiet {
            return self.run(task).await;
        }
        set_quiet_hook();
        let outcome = self.run(move || catch_quietly(task)).await?;
        outcome.ok_or_else(|| PoolError::Panicked("its circuits are not to be quoted".to_owned()))
    }

    /// Waits until a thread of the pool is free, running nothing
    pub async fn until_free(&self) {
        let _ = self.run(|| ()).await;
    }

    /// Runs the task on a thread of the pool, and blocks until it is done
    pub fn run_blocking<T: Send + 'static>(
        &self,
        task: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, PoolError> {
        let (sender, receiver) = mpsc::channel();
        self.queue_task(task, move |result| {
            let _ = sender.send(result);
        })?;
        receiver.recv().map_err(|_| PoolError::Closed)?
    }

    /// Queues the task for a thread, which hands its result to `answer`
    fn queue_task<T: Send + 'static>(
        &self,
        task: impl FnOnce() -> T + Send + 'static,
        answer: impl FnOnce(Result<T, PoolError>) + Send + 'static,
    ) -> Result<(), PoolError> {
        let task: Task = Box::new(move || {
            let result = catch_unwind(AssertUnwindSafe(task))
                .map_err(|panic| PoolError::Panicked(get_panic_message(panic.as_ref())));
            answer(result);
        });
        self.tasks.send(task).map_err(|_| PoolError::Closed)
    }
}

/// Has a panic on a quiet thread tell its place alone
fn set_quiet_hook() {
    QUIET_HOOK.call_once(|| {
        let tell = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            if !IS_QUIET.get() {
                return tell(panic);
            }
            if let Some(place) = panic.location() {
                eprintln!(
                    "circuit work panicked at {place}, on circuits that are not to be quoted"
                );
            }
        }));
    });
}

/// Runs the task with its thread quiet; none if it panics
fn catch_quietly<T>(task: impl FnOnce() -> T) -> Option<T> {
    IS_QUIET.set(true);
    let result = catch_unwind(AssertUnwindSafe(task));
    IS_QUIET.set(false);
    result.ok()
}

/// Starts a thread that runs the tasks of the queue
fn start_thread(index: usize, queue: Arc<Mutex<Receiver<Task>>>) -> std::io::Result<()> {
    thread::Builder::new()
        .name(format!("circuit-{index}"))
        .stack_size(STACK_SIZE)
        .spawn(move || run_tasks(&queue))?;
    Ok(())
}

/// Runs the queue's tasks until no handle of the pool is left
fn run_tasks(queue: &Mutex<Receiver<Task>>) {
    loop {
        let task = queue.lock().unwrap_or_else(PoisonError::into_inner).recv();
        match task {
            Ok(task) => task(),
            // every handle of the pool is gone
            Err(_) => return,
        }
    }
}

/// The message of a panic, empty if it has none
fn get_panic_message(panic: &(dyn Any + Send)) -> String {
    // a panic's message is a `&str` or a `String`, by how it was raised
    if let Some(message) = panic.downcast_ref::<&str>() {
        return (*message).to_owned();
    }
    panic.downcast_ref::<String>().cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_quiet_task_does_not_tell_what_it_panicked_with() {
        let pool = CircuitPool::new(1).unwrap();

        let loud = pool.run_quietly_if(false, || panic!("bell")).await;
        let quiet: Result<(), _> = pool.run_quietly_if(true, || panic!("bell")).await;

        assert_eq!(loud, Err::<(), _>(PoolError::Panicked("bell".to_owned())));
        assert!(!quiet.unwrap_err().to_string().contains("bell"));
        assert!(!pool.run(|| IS_QUIET.get()).await.unwrap());
        assert_eq!(pool.run_quietly_if(true, || 1).await, Ok(1));
    }

    #[test]
    fn a_task_has_a_large_stack_and_its_panic_is_an_error() {
        /// Recurses to the depth, holding a page of the stack at each level
        fn descend(depth: u32) -> u32 {
            let frame = std::hint::black_box([0u8; 4096]);
            if depth == 0 {
                u32::from(frame[0])
            } else {
                descend(depth - 1) + u32::from(frame[1])
            }
        }
        let pool = CircuitPool::new(1).unwrap();

        assert_eq!(pool.run_blocking(|| descend(1000)), Ok(0));
        assert_eq!(
            pool.run_blocking(|| panic!("boom")),
            Err::<(), _>(PoolError::Panicked("boom".to_owned()))
        );
        assert_eq!(pool.run_blocking(|| 1), Ok(1));
    }
}
