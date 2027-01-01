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

//! The request to stop a job or a recalibration under way, made from another thread

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Asks a job or a recalibration to stop; its clones all ask the same one
#[derive(Clone, Default)]
pub struct Cancellation {
    // `Arc` for the thread that asks and the thread that recalibrates to share it, `Mutex`
    // for one at a time to look at it
    state: Arc<Mutex<CancellationState>>,
}

/// What the clones of a [`Cancellation`] share
#[derive(Default)]
struct CancellationState {
    is_requested: bool,
    /// stops what the instruments do now, once they do something
    // a closure, as a cluster's run and the tuner's session are stopped in ways of their own
    stop: Option<Box<dyn Fn() + Send>>,
}

impl Cancellation {
    /// Asks for a job to stop at once, or for a recalibration to stop before its next node, or a
    /// coupler node's next current
    ///
    /// The tuner's session ignores a stop while it runs no node, so ask again until the
    /// recalibration has returned.
    pub fn request(&self) {
        let mut state = self.lock();
        state.is_requested = true;
        if let Some(stop) = &state.stop {
            stop();
        }
    }

    /// Whether a stop has been asked for
    pub fn is_requested(&self) -> bool {
        self.lock().is_requested
    }

    /// Keeps what stops the instruments, for a request to use. One that was made before uses it now
    pub(crate) fn watch(&self, stop: impl Fn() + Send + 'static) {
        let mut state = self.lock();
        if state.is_requested {
            stop();
        }
        state.stop = Some(Box::new(stop));
    }

    /// The shared state, for one to look at
    // a lock that a panicking thread held is taken all the same
    fn lock(&self) -> MutexGuard<'_, CancellationState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
