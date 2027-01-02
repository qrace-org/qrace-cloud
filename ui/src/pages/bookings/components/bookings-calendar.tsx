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


import type { EventInput } from "@fullcalendar/react";
import interactionPlugin from "@fullcalendar/react/interaction";
import listPlugin from "@fullcalendar/react/list";
import timeGridPlugin from "@fullcalendar/react/timegrid";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { DateTime, Interval } from "luxon";
import { useMemo, useState } from "react";
import { ErrorText } from "@/components/ui/error-text";
import { EventCalendar } from "@/components/ui/event-calendar";
import { useBookers } from "@/hooks/use-bookers";
import { useIsPhone } from "@/hooks/use-is-phone";
import {
  type Booking,
  getBookingsQuery,
  isForCalibration,
} from "@/lib/api/bookings";

const PLUGINS = [timeGridPlugin, listPlugin, interactionPlugin];

/** Shows the bookings of a chip week by week: on a grid of hours, or on a phone as a list. */
export function BookingsCalendar({
  deviceName,
  onOpen,
  onChoose,
}: Props) {
  const isPhone = useIsPhone();
  const findBooker = useBookers();
  const [week, setWeek] = useState(() => getWeek(DateTime.now()));
  const { data: bookings, error } = useQuery({
    ...getBookingsQuery(deviceName, week),
    placeholderData: keepPreviousData,
  });
  const events = useMemo(
    () =>
      bookings?.map((booking): EventInput => {
        const { user, project, isOwn } = findBooker(booking);
        const holder =
          booking.scope === "project"
            ? (project?.name ?? "Project")
            : (user ?? "Booked");
        const isPending = booking.status === "pending";
        return {
          id: booking.id,
          title: isForCalibration(booking)
            ? `${holder} – Calibration${isPending ? " (pending)" : ""}`
            : holder,
          className: isPending ? "opacity-60" : undefined,
          start: booking.starts_at,
          end: booking.ends_at,
          extendedProps: { booking },
          ...(!isOwn && {
            color: "hsl(var(--muted-foreground))",
            contrastColor: "hsl(var(--background))",
          }),
        };
      }),
    [bookings, findBooker],
  );

  return (
    <section
      className="grid gap-3 outline-none"
      aria-label="Calendar"
      data-list
      tabIndex={-1}
    >
      <ErrorText error={error} />
      <EventCalendar
        // a calendar takes its first view only once
        key={String(isPhone)}
        plugins={PLUGINS}
        initialView={isPhone ? "listWeek" : "timeGridWeek"}
        initialDate={week.start.toJSDate()}
        headerToolbar={{ start: "title", end: "today prev,next" }}
        height={isPhone ? "auto" : "70vh"}
        firstDay={1}
        allDaySlot={false}
        nowIndicator
        scrollTime="07:00:00"
        noEventsContent="No bookings"
        events={events}
        eventInteractive
        eventClick={({ event }) => onOpen(event.extendedProps.booking)}
        datesSet={({ start }) => setWeek(getWeek(DateTime.fromJSDate(start)))}
        selectable
        selectMirror
        selectOverlap={false}
        selectAllow={({ start }) => start.getTime() > Date.now()}
        select={({ start, end }) =>
          onChoose({
            start: DateTime.fromJSDate(start),
            minutes: (end.getTime() - start.getTime()) / 60_000,
          })
        }
      />
    </section>
  );
}

interface Props {
  deviceName: string;
  /** Called with a booking that is clicked. */
  onOpen: (booking: Booking) => void;
  /** Called with a time that is clicked or drawn on the grid. */
  onChoose: (time: { start: DateTime; minutes: number }) => void;
}

/** Finds the week that a time is in, from Monday on. */
function getWeek(time: DateTime): Interval<true> {
  const start = time.startOf("week");
  return Interval.fromDateTimes(start, start.plus({ weeks: 1 })) as Interval<true>;
}
