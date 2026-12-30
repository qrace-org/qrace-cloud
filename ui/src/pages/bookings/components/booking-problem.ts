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
    return { field: "start", message: "Required" };
  }
  // luxon moves an hour that is not there to the next
  if (!text.startsWith(start.toFormat(FIELD_FORMAT))) {
    return { field: "start", message: "Skipped by the clock change" };
  }
  if (start < DateTime.now()) {
    return { field: "start", message: "Must be in the future" };
  }
  if (start > DateTime.now().plus({ days: max_days_ahead })) {
    return { field: "start", message: `Max ${max_days_ahead} days ahead` };
  }
  if (minutes * 60 < min_length) {
    return { field: "minutes", message: `Min ${formatLength(min_length)}` };
  }
  if (minutes * 60 > max_length) {
    return { field: "minutes", message: `Max ${formatLength(max_length)}` };
  }
  const time = Interval.after(start, { minutes });
  const other = others.find((booking) => time.overlaps(getInterval(booking)));
  if (other) {
    const hours = getInterval(other).toLocaleString(DateTime.TIME_SIMPLE);
    return { field: "start", message: `Overlaps ${hours}` };
  }
  const day = Interval.after(start.toUTC().startOf("day"), { days: 1 });
  const mine = others.filter(
    (booking) =>
      booking.user_id === userId && day.overlaps(getInterval(booking)),
  );
  if (mine.length >= max_per_day) {
    return { field: "start", message: formatMaxPerDay(max_per_day) };
  }
  return undefined;
}

/** Writes a length of time as "1 h 30 min". */
export function formatLength(seconds: number): string {
  const { hours, minutes, seconds: rest } = Duration.fromObject({ seconds })
    .shiftTo("hours", "minutes", "seconds")
    .toObject();
  return [hours && `${hours} h`, minutes && `${minutes} min`, rest && `${rest} s`]
    .filter(Boolean)
    .join(" ");
}

/** Writes how often one may book, as "One booking per day (UTC)". */
export function formatMaxPerDay(times: number): string {
  return times === 1
    ? "One booking per day (UTC)"
    : `Max ${times} bookings per day (UTC)`;
}

function getInterval({ starts_at, ends_at }: Booking): Interval {
  return Interval.fromDateTimes(
    DateTime.fromISO(starts_at),
    DateTime.fromISO(ends_at),
  );
}
