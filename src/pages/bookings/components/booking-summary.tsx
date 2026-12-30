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


import { useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { DateTime } from "luxon";
import { BookingTimes } from "@/components/booking-times";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { SheetTitle } from "@/components/ui/sheet";
import { meQuery } from "@/lib/api/auth";
import {
  type Booking,
  cancelBooking,
  getBookingsKey,
} from "@/lib/api/bookings";
import { useBookers } from "./use-bookers";

/** Shows a booking in the panel at the side, where the one who made it or an administrator can cancel it. */
export function BookingSummary({ deviceName, booking, onCancelled }: Props) {
  const queryClient = useQueryClient();
  const { data: me } = useSuspenseQuery(meQuery);
  const bookers = useBookers();
  const isMine = booking.user_id === me.id;
  const name = booking.user_id && bookers.get(booking.user_id);
  const hasBegun = DateTime.fromISO(booking.starts_at) <= DateTime.now();

  async function handleCancel() {
    try {
      await cancelBooking(deviceName, booking.id);
    } finally {
      // it may be cancelled already, so also if it fails
      await queryClient.invalidateQueries({
        queryKey: getBookingsKey(deviceName),
      });
    }
    onCancelled();
  }

  return (
    <div className="grid gap-6">
      <SheetTitle className="pr-6 [overflow-wrap:anywhere]">
        {isMine ? "Your booking" : `Booked by ${name ?? "somebody else"}`}
      </SheetTitle>
      <div className="text-sm">
        <BookingTimes booking={booking} />
      </div>
      {isMine && !hasBegun && (
        <p className="text-sm text-muted-foreground">
          To have it at another time, cancel it and make another.
        </p>
      )}
      {(isMine || me.is_admin) &&
        (hasBegun ? (
          <p className="text-sm text-muted-foreground">
            It has begun, so it cannot be cancelled.
          </p>
        ) : (
          <ConfirmDialog
            trigger={<Button variant="outline">Cancel booking</Button>}
            title={`Cancel ${isMine ? "your" : "this"} booking?`}
            description="The time is free at once, and anyone may book it."
            confirmText="Cancel booking"
            onConfirm={handleCancel}
          />
        ))}
    </div>
  );
}

interface Props {
  deviceName: string;
  booking: Booking;
  onCancelled: () => void;
}
