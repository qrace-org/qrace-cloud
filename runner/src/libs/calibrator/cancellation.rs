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

//! The request to stop a recalibration under way, made from another thread

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use qrace_tuner::Stopper;

/// Asks a recalibration to stop; its clones all ask the same one
#[derive(Debug, Clone, Default)]
pub struct Cancellation {
    // `Arc` for the thread that asks and the thread that recalibrates to share it, `Mutex`
    // for one at a time to look at it
    state: Arc<Mutex<CancellationState>>,
}

/// What the clones of a [`Cancellation`] share
#[derive(Debug, Default)]
struct CancellationState {
    is_requested: bool,
    /// stops the tuner's session, once there is one
    stopper: Option<Stopper>,
}

impl Cancellation {
    /// Asks for the recalibration to stop before its next node, or a coupler node's next
    /// current
    ///
    /// The tuner's session ignores a stop while it runs no node, so ask again until the
    /// recalibration has returned.
    pub fn request(&self) {
        let mut state = self.lock();
        state.is_requested = true;
        if let Some(stopper) = &state.stopper {
            stopper.stop();
        }
    }

    /// Whether a stop has been asked for
    pub fn is_requested(&self) -> bool {
        self.lock().is_requested
    }

    /// Keeps what stops the tuner's session, for a request to use
    pub(crate) fn watch(&self, stopper: Stopper) {
        self.lock().stopper = Some(stopper);
    }

    /// The shared state, for one to look at
    // a lock that a panicking thread held is taken all the same
    fn lock(&self) -> MutexGuard<'_, CancellationState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
