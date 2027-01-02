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


import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router-dom";
import { BookingTimes } from "@/components/booking-times";
import { ProjectName } from "@/components/project-name";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { useBookers } from "@/hooks/use-bookers";
import { getNextBookingsQuery } from "@/lib/api/bookings";
import type { Device } from "@/lib/api/devices";

const MAX_SHOWN = 5;

/** Lists when a chip is booked next. The chip keeps its bookings itself, so without it there is no telling. */
export function NextBookings({ device }: Props) {
  const findBooker = useBookers();
  const { data: bookings, error } = useQuery(getNextBookingsQuery(device.name));

  return (
    <Card>
      <CardHeader>
        <CardTitle>Bookings</CardTitle>
      </CardHeader>
      <CardContent className="text-sm">
        {bookings?.length === 0 && <p className="text-muted-foreground">No bookings</p>}
        {error && (
          <p className="mb-3 text-muted-foreground">
            {bookings ? "May be outdated" : "Not available"}
          </p>
        )}
        <ul className="grid gap-3">
          {bookings?.slice(0, MAX_SHOWN).map((booking) => {
            const { user, project, isOwn } = findBooker(booking);
            return (
              <li key={booking.id} className="flex justify-between gap-4">
                <BookingTimes booking={booking} />
                {isOwn && (
                  <span className="font-medium text-link [overflow-wrap:anywhere]">
                    {project ? <ProjectName project={project} /> : user}
                  </span>
                )}
              </li>
            );
          })}
        </ul>
        <Button variant="outline" size="sm" className="mt-4 w-full" asChild>
          <Link to="bookings">View all</Link>
        </Button>
      </CardContent>
    </Card>
  );
}

interface Props {
  device: Device;
}
