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


import { queryOptions } from "@tanstack/react-query";
import { DateTime, type Interval } from "luxon";
import { client } from "./client";
import type { components } from "./schema";

// the most that the cloud gives at once
const LIMIT = 200;

export type Booking = components["schemas"]["Booking"];
export type BookingRules = components["schemas"]["BookingRules"];

/** What all queries of a chip's bookings begin with, to ask for them again. The chip has to be online to answer any of them. */
export function getBookingsKey(name: string) {
  return ["devices", name, "bookings"];
}

/** The bookings of a chip that are not over, by when they start. */
export function getNextBookingsQuery(name: string) {
  return queryOptions({
    queryKey: getBookingsKey(name),
    queryFn: async () => {
      const now = Date.now();
      // the cloud picks them by when they start, and one that has started may still last
      const since = DateTime.now().minus({ days: 1 }).toUTC().toISO();
      const bookings = await listBookings(name, { since });
      return bookings.filter(({ ends_at }) => Date.parse(ends_at) > now);
    },
  });
}

/** All bookings of a chip that start within some time. */
export function getBookingsQuery(name: string, { start, end }: Interval<true>) {
  const query = { since: start.toUTC().toISO(), until: end.toUTC().toISO() };
  return queryOptions({
    queryKey: [...getBookingsKey(name), query],
    queryFn: () => listBookings(name, query),
  });
}

/** What a chip allows in a booking. */
export function getBookingRulesQuery(name: string) {
  return queryOptions({
    queryKey: ["devices", name, "booking-rules"],
    queryFn: async () => {
      const { data } = await client.GET("/devices/{name}/booking-rules", {
        params: { path: { name } },
      });
      return data!;
    },
  });
}

/** Books a chip for oneself. */
export async function createBooking(
  name: string,
  { start, end }: Interval<true>,
): Promise<Booking> {
  const { data } = await client.POST("/devices/{name}/bookings", {
    params: { path: { name } },
    body: { starts_at: start.toUTC().toISO(), ends_at: end.toUTC().toISO() },
  });
  return data!;
}

/** Cancels a booking that has not started. */
export async function cancelBooking(name: string, id: string) {
  await client.DELETE("/devices/{name}/bookings/{id}", {
    params: { path: { name, id } },
  });
}

/** Asks for one part after the other, as a booking that is left out would look like a time that is free. */
async function listBookings(
  name: string,
  query: { since: string; until?: string },
): Promise<Booking[]> {
  const bookings: Booking[] = [];
  let isMore = true;
  while (isMore) {
    const { data } = await client.GET("/devices/{name}/bookings", {
      params: {
        path: { name },
        query: { ...query, skip: bookings.length, limit: LIMIT },
      },
    });
    bookings.push(...data!.data);
    isMore = data!.data.length === LIMIT;
  }
  return bookings;
}
