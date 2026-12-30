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

import { type UseQueryResult, useQueries } from "@tanstack/react-query";
import { type Booking, getMyNextBookingsQuery } from "@/lib/api/bookings";
import type { Device } from "@/lib/api/devices";

export interface MyBooking extends Booking {
  /** The name of the chip that is booked. */
  chip: string;
}

/**
 * Gathers one's next bookings of all chips. Each chip keeps its own, so one that is not online cannot tell.
 *
 * @param devices - the chips to ask
 * @returns the bookings that are not over, by when they start; the names of the chips that did not tell, and of those
 *   that no longer do; and whether some are still asked
 */
export function useMyBookings(devices: Device[]) {
  const results = useQueries({
    queries: devices.map(({ name }) => getMyNextBookingsQuery(name)),
  });

  const failed = devices
    .map(({ name }, index) => ({ name, result: results[index] }))
    .filter(({ result }) => result.isError);

  return {
    bookings: results
      .flatMap((result, index) => getBookings(result, devices[index].name))
      .filter(({ ends_at }) => Date.parse(ends_at) > Date.now())
      .sort((a, b) => Date.parse(a.starts_at) - Date.parse(b.starts_at)),
    missing: failed
      .filter(({ result }) => !result.data)
      .map(({ name }) => name),
    outdated: failed
      .filter(({ result }) => result.data)
      .map(({ name }) => name),
    isPending: results.some(({ isPending }) => isPending),
  };
}

function getBookings({ data }: UseQueryResult<Booking[]>, chip: string) {
  return (data ?? []).map((booking): MyBooking => ({ ...booking, chip }));
}
