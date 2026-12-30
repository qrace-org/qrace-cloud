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


import { DateTime, Duration, Interval } from "luxon";
import type { Booking, BookingRules } from "@/lib/api/bookings";

/** How the browser's field for a day and a time writes them, where the reader is. */
export const FIELD_FORMAT = "yyyy-MM-dd'T'HH:mm";

/** What a chip would refuse in a booking, and which field of the form it is about. */
interface Problem {
  field: "start" | "minutes";
  message: string;
}

/**
 * Finds why a chip would refuse a booking, as far as its rules and its other bookings tell.
 *
 * @param text - when it is to start, as the browser's field has it
 * @param minutes - how long it is to last
 * @param others - the bookings that the chip has
 * @param userId - who is to have it
 */
export function findProblem(
  text: string,
  minutes: number,
  rules: BookingRules,
  others: Booking[],
  userId: string,
): Problem | undefined {
  const { max_days_ahead, max_per_day, min_length, max_length } = rules;
  const start = DateTime.fromISO(text);
  if (!start.isValid) {
    return { field: "start", message: "Give a day and a time." };
  }
  // luxon moves an hour that is not there to the next
  if (!text.startsWith(start.toFormat(FIELD_FORMAT))) {
    const message = "The clocks skip this time on that day. Choose another.";
    return { field: "start", message };
  }
  if (start < DateTime.now()) {
    return { field: "start", message: "This time has passed." };
  }
  if (start > DateTime.now().plus({ days: max_days_ahead })) {
    const message = `A booking starts within ${max_days_ahead} days.`;
    return { field: "start", message };
  }
  if (minutes * 60 < min_length || minutes * 60 > max_length) {
    return { field: "minutes", message: `${formatLengths(rules)}.` };
  }
  const time = Interval.after(start, { minutes });
  const other = others.find((booking) => time.overlaps(getInterval(booking)));
  if (other) {
    const hours = getInterval(other).toLocaleString(DateTime.TIME_SIMPLE);
    return { field: "start", message: `The chip is booked then: ${hours}.` };
  }
  const day = Interval.after(start.toUTC().startOf("day"), { days: 1 });
  const mine = others.filter(
    (booking) =>
      booking.user_id === userId && day.overlaps(getInterval(booking)),
  );
  if (mine.length >= max_per_day) {
    const bookings =
      mine.length === 1 ? "a booking" : `${mine.length} bookings`;
    const message = `You already have ${bookings} that day. A chip can be booked ${formatTimes(max_per_day)}, counted in UTC.`;
    return { field: "start", message };
  }
  return undefined;
}

/** Writes how long a booking may be, as "A booking lasts from 2 minutes to 6 hours". */
export function formatLengths({ min_length, max_length }: BookingRules) {
  return `A booking lasts from ${formatLength(min_length)} to ${formatLength(max_length)}`;
}

/** Writes a length of time in words, as "1 hour, 30 minutes". */
export function formatLength(seconds: number): string {
  return Duration.fromObject({ seconds }).rescale().toHuman();
}

/** Writes how often a day something may be done, as "once a day". */
export function formatTimes(times: number): string {
  return times === 1 ? "once a day" : `${times} times a day`;
}

function getInterval({ starts_at, ends_at }: Booking): Interval {
  return Interval.fromDateTimes(
    DateTime.fromISO(starts_at),
    DateTime.fromISO(ends_at),
  );
}
