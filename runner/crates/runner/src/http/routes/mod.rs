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

//! The API's routes, a file for each resource, each opening with the table of its routes

mod bookings;
mod devices;
mod docs;
mod jobs;
mod logfiles;
mod recalibration;
mod root;
mod switch;
mod users;

use crate::http::router::Route;

/// The tables of the files, in the order the Python backend declares their routes, which is
/// the order they are matched in
pub(crate) const TABLES: &[&[Route]] = &[
    docs::ROUTES,
    root::ROUTES,
    logfiles::ROUTES,
    devices::ROUTES,
    users::ROUTES,
    bookings::ROUTES,
    jobs::ROUTES,
    recalibration::ROUTES,
    switch::ROUTES,
];
