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


import { DateTime, Interval } from "luxon";
import { type Booking, isForCalibration } from "@/lib/api/bookings";

/** Shows the day of a booking, or its days, and the hours below, all where the reader is, and whether it is for calibration. */
export function BookingTimes({ booking }: Props) {
  const start = DateTime.fromISO(booking.starts_at);
  const end = DateTime.fromISO(booking.ends_at);
  const days = Interval.fromDateTimes(start, end);

  return (
    <div>
      <p>{days.toLocaleString(DateTime.DATE_MED)}</p>
      <p className="whitespace-nowrap text-muted-foreground">
        {start.toLocaleString(DateTime.TIME_SIMPLE)} –{" "}
        {end.toLocaleString(DateTime.TIME_SIMPLE)}
      </p>
      {isForCalibration(booking) && (
        <p className="text-muted-foreground">
          Calibration{booking.status === "pending" && " (pending)"}
        </p>
      )}
    </div>
  );
}

interface Props {
  booking: Booking;
}
