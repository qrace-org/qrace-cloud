// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! When a waiting job is likely to start, in seconds from now

use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use qrace_runner::services::bookings::{Booking, Holder, TaskType};
use qrace_runner::services::jobs::{Agenda, WaitingJob};

const MAX_IDLE: i64 = 900;

/// The time so many seconds from now, which is 1970 here
fn at(seconds: i64) -> DateTime<Utc> {
    DateTime::UNIX_EPOCH + TimeDelta::seconds(seconds)
}

/// A job named after its user, which runs for so many seconds
fn job(user: &str, seconds: f64) -> WaitingJob {
    WaitingJob {
        id: user.to_owned(),
        holders: Holder::list_of_job(Some(user), None),
        seconds,
        is_booking_excluded: false,
    }
}

/// A job named after its user, which is for a project and runs for so many seconds
fn job_for(user: &str, project: &str, seconds: f64) -> WaitingJob {
    WaitingJob {
        holders: Holder::list_of_job(Some(user), Some(project)),
        ..job(user, seconds)
    }
}

/// The user's booking from the one second to the other
fn booking(user: &str, start: i64, end: i64) -> Booking {
    Booking {
        id: format!("{user} {start}"),
        device_name: "loke".to_owned(),
        user_id: Some(user.to_owned()),
        project_id: None,
        start_utc: at(start),
        end_utc: at(end),
        total_duration: (end - start) as f64,
        task_types: vec![TaskType::Ordinary],
        is_pending: false,
    }
}

/// An agenda of a device that is free now
fn agenda(jobs: &[WaitingJob], bookings: &[Booking]) -> Agenda {
    Agenda {
        free_at: at(0),
        jobs: jobs.to_vec(),
        bookings: bookings.to_vec(),
        max_idle: TimeDelta::seconds(MAX_IDLE),
        last_runs: HashMap::new(),
    }
}

/// In how many seconds the user's job starts
fn find_start(agenda: &Agenda, user: &str) -> Option<i64> {
    let start = agenda.clone().find_start(user)?;
    Some((start - at(0)).num_seconds())
}

#[test]
fn a_job_starts_after_those_before_it() {
    let mut agenda = agenda(&[job("ada", 10.0), job("ben", 20.0), job("eve", 5.0)], &[]);
    agenda.free_at = at(7);

    assert_eq!(find_start(&agenda, "ada"), Some(7));
    assert_eq!(find_start(&agenda, "ben"), Some(17));
    assert_eq!(find_start(&agenda, "eve"), Some(37));
    assert_eq!(find_start(&agenda, "no job's"), None);
}

#[test]
fn a_job_too_long_for_the_time_before_a_booking_is_overtaken() {
    let jobs = [job("ada", 200.0), job("ben", 50.0)];
    let agenda = agenda(&jobs, &[booking("eve", 100, 400)]);

    assert_eq!(find_start(&agenda, "ben"), Some(0));
    assert_eq!(find_start(&agenda, "ada"), Some(400));
}

#[test]
fn a_bookers_jobs_go_first_in_their_booking() {
    let mut excluded = job("eve", 5.0);
    excluded.id = "excluded".to_owned();
    excluded.is_booking_excluded = true;
    let jobs = [job("ada", 10.0), excluded, job("eve", 30.0)];
    let agenda = agenda(&jobs, &[booking("eve", 0, 600)]);

    assert_eq!(find_start(&agenda, "eve"), Some(0));
    assert_eq!(find_start(&agenda, "ada"), Some(600));
    assert_eq!(find_start(&agenda, "excluded"), Some(610));
}

#[test]
fn a_job_runs_in_a_booking_whose_booker_is_idle() {
    let mut agenda = agenda(&[job("ada", 10.0)], &[booking("eve", -100, 3600)]);
    assert_eq!(find_start(&agenda, "ada"), Some(MAX_IDLE - 100));

    agenda
        .last_runs
        .insert(Holder::User("eve".to_owned()), at(-40));
    assert_eq!(find_start(&agenda, "ada"), Some(MAX_IDLE - 40));
}

#[test]
fn the_jobs_for_a_project_go_first_in_its_booking_until_its_members_are_idle() {
    let jobs = [
        job("ada", 10.0),
        job_for("ben", "p1", 30.0),
        job_for("eve", "p1", 20.0),
    ];
    let booking = Booking {
        project_id: Some("p1".to_owned()),
        ..booking("eve", 0, 3600)
    };
    let agenda = agenda(&jobs, &[booking]);

    assert_eq!(find_start(&agenda, "ben"), Some(0));
    assert_eq!(find_start(&agenda, "eve"), Some(30));
    assert_eq!(find_start(&agenda, "ada"), Some(50 + MAX_IDLE));
}

#[test]
fn a_booking_for_calibration_has_no_time_for_others_and_for_jobs_only_if_it_says_so() {
    let jobs = [job("ada", 10.0), job("eve", 20.0)];
    for (task_types, expected) in [
        (vec![TaskType::Calibration], [3600, 3610]),
        (vec![TaskType::Ordinary, TaskType::Calibration], [3600, 0]),
    ] {
        let booking = Booking {
            task_types,
            ..booking("eve", 0, 3600)
        };
        let agenda = agenda(&jobs, &[booking]);

        let starts = ["ada", "eve"].map(|user| find_start(&agenda, user));
        assert_eq!(starts, expected.map(Some));
    }
}
