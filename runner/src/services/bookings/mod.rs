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

//! The bookings: who has a device to themselves, and when, within the device's limits

mod holder;
mod rules;
mod store;
mod task_type;

pub use holder::Holder;
pub use rules::{BookingError, approve, book, cancel, change, decline, delete_expired, find_own};
pub use store::{
    Booking, BookingColumn, BookingQuery, INDIVIDUAL_SCOPE, PROJECT_SCOPE, active, delete,
    delete_calibrations_of, delete_of_project, get, holder_active_at, insert, list, next,
    next_calibration, overlapping,
};
pub use task_type::TaskType;
