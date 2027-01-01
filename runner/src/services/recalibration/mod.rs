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

//! The recalibrations of the devices: when each is due, how a heavy worker runs one, and how
//! each went

mod due;
mod recipes;
mod run;
mod store;

pub use due::{restart, schedule_next};
pub use recipes::{next_runs, sync_recipes};
pub use run::{RecalibrationError, delete_expired, fail_abandoned, run_due};
pub use store::{
    CancelOutcome, Claimed, Recalibration, cancel, claim_due, delete_ended_before, end,
    fail_started, find, find_nodes, insert_results, is_cancel_requested, is_under_way, list,
    list_results, next, queue_run, schedule, stop, update_nodes,
};
