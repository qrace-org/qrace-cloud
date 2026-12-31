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

mod rules;
mod store;

pub use rules::{BookingError, book, cancel, change, delete_expired};
pub use store::{
    Booking, BookingColumn, BookingQuery, active, booker_active_at, delete, get, insert, list,
    next, overlapping,
};
