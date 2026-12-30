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


import { useQuery, useSuspenseQuery } from "@tanstack/react-query";
import { DateTime, Interval } from "luxon";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { meQuery } from "@/lib/api/auth";
import {
  type Booking,
  type Device,
  getNextBookingsQuery,
} from "@/lib/api/devices";

const MAX_SHOWN = 5;

/** Lists when a chip is booked next. The chip keeps its bookings itself, so without it there is no telling. */
export function NextBookings({ device }: Props) {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: bookings, error } = useQuery(getNextBookingsQuery(device.name));

  return (
    <Card>
      <CardHeader>
        <CardTitle>Next bookings</CardTitle>
        <CardDescription>
          A booked chip runs the jobs of one person.
        </CardDescription>
      </CardHeader>
      <CardContent className="text-sm">
        {bookings?.length === 0 && <p>There are none.</p>}
        {!bookings && error && (
          <p>
            {device.is_online
              ? error.message
              : "They cannot be shown while the chip is offline."}
          </p>
        )}
        <ul className="grid gap-3">
          {bookings?.slice(0, MAX_SHOWN).map((booking) => (
            <li key={booking.id} className="flex justify-between gap-4">
              {formatTimes(booking)}
              {booking.user_id === me.id && (
                <span className="font-medium text-primary">Yours</span>
              )}
            </li>
          ))}
        </ul>
      </CardContent>
    </Card>
  );
}

interface Props {
  device: Device;
}

function formatTimes({ starts_at, ends_at }: Booking): string {
  return Interval.fromDateTimes(
    DateTime.fromISO(starts_at),
    DateTime.fromISO(ends_at),
  ).toLocaleString(DateTime.DATETIME_MED);
}
