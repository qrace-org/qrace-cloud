// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.


import { Settings } from "luxon";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Booking } from "@/lib/api/bookings";
import { findProblem } from "../components/booking-problem";

const NOW = "2027-01-04T10:00:00Z";
const RULES = {
  min_length: 120,
  max_length: 21600,
  max_per_day: 1,
  max_idle_time: 900,
  max_days_ahead: 30,
};

beforeEach(() => {
  vi.useFakeTimers({ now: new Date(NOW) });
  Settings.defaultZone = "Europe/Stockholm";
  Settings.defaultLocale = "en-US";
});

afterEach(() => {
  vi.useRealTimers();
  Settings.defaultZone = "system";
});

it.each([
  ["", 60, "start", "Give a day and a time."],
  ["2027-01-04T10:59", 60, "start", "This time has passed."],
  ["2027-02-04T11:00", 60, "start", "A booking starts within 30 days."],
  ["2027-01-05T11:00", 1, "minutes", "A booking lasts from 2 minutes to 6 hours."],
  ["2027-01-05T11:00", 361, "minutes", "A booking lasts from 2 minutes to 6 hours."],
])("refuses a booking at %j of %d minutes", (start, minutes, field, message) => {
  expect(findBookingProblem(start, minutes)).toEqual({ field, message });
});

it("refuses an hour that the clocks skip, and not one that they repeat", () => {
  vi.setSystemTime("2027-03-20T10:00:00Z");
  expect(findBookingProblem("2027-03-28T02:30", 60)).toEqual({
    field: "start",
    message: "The clocks skip this time on that day. Choose another.",
  });
  expect(findBookingProblem("2027-03-28T03:00", 60)).toBeUndefined();

  vi.setSystemTime("2027-10-20T10:00:00Z");
  expect(findBookingProblem("2027-10-31T02:30", 60)).toBeUndefined();
});

it("refuses a time that is taken, and says until when", () => {
  const others = [makeBooking("2027-01-05T10:00:00Z", "2027-01-05T12:00:00Z")];

  expect(findBookingProblem("2027-01-05T10:30", 60, others)?.message).toMatch(
    /^The chip is booked then: 11:00\s–\s1:00\sPM\.$|^The chip is booked then: 11:00\sAM\s–\s1:00\sPM\.$/,
  );
  expect(findBookingProblem("2027-01-05T10:00", 60, others)).toBeUndefined();
  expect(findBookingProblem("2027-01-05T13:00", 60, others)).toBeUndefined();
});

it("counts one's own bookings of a day in UTC", () => {
  const mine = [makeBooking("2027-01-05T22:00:00Z", "2027-01-05T22:30:00Z", "grace")];

  // half past midnight in Stockholm is still the day before in UTC
  expect(findBookingProblem("2027-01-06T00:30", 15, mine)?.message).toBe(
    "You already have a booking that day. A chip can be booked once a day, counted in UTC.",
  );
  expect(findBookingProblem("2027-01-06T01:30", 15, mine)).toBeUndefined();
});

function findBookingProblem(start: string, minutes: number, others: Booking[] = []) {
  return findProblem(start, minutes, RULES, others, "grace");
}

function makeBooking(starts_at: string, ends_at: string, user_id?: string): Booking {
  return { id: starts_at, starts_at, ends_at, user_id };
}
