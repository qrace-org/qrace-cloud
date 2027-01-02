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

import { useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "react-router-dom";
import { BookingTimes } from "@/components/booking-times";
import { ChipName, ChipNames } from "@/components/chip-name";
import { devicesQuery } from "@/lib/api/devices";
import { DashboardCard } from "./dashboard-card";
import { type MyBooking, useMyBookings } from "./use-my-bookings";

const MAX_SHOWN = 5;

/** Lists one's next bookings of all chips. */
export function BookingsCard() {
  const { data: devices } = useSuspenseQuery(devicesQuery);
  const { bookings, missing, outdated, isPending } = useMyBookings(devices);
  const isEmpty = !isPending && missing.length === 0 && bookings.length === 0;

  return (
    <DashboardCard title="Bookings">
      {isEmpty && <p className="text-sm text-muted-foreground">No bookings</p>}
      <ul className="grid gap-3 text-sm empty:hidden">
        {bookings.slice(0, MAX_SHOWN).map((booking) => (
          <BookingItem
            key={`${booking.chip} ${booking.id}`}
            booking={booking}
          />
        ))}
      </ul>
      {missing.length > 0 && (
        <p className="text-sm text-muted-foreground">
          Not available: <ChipNames names={missing} />
        </p>
      )}
      {outdated.length > 0 && (
        <p className="text-sm text-muted-foreground">
          May be outdated: <ChipNames names={outdated} />
        </p>
      )}
    </DashboardCard>
  );
}

function BookingItem({ booking }: { booking: MyBooking }) {
  return (
    <li className="flex justify-between gap-4">
      <Link
        to={`/chips/${encodeURIComponent(booking.chip)}/bookings`}
        className="font-medium underline-offset-4 hover:underline [overflow-wrap:anywhere]"
      >
        <ChipName name={booking.chip} />
      </Link>
      <div className="text-right">
        <BookingTimes booking={booking} />
      </div>
    </li>
  );
}
