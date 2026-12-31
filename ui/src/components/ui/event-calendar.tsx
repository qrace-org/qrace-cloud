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


import FullCalendar, { type CalendarOptions } from "@fullcalendar/react";
import classicTheme from "@fullcalendar/react/themes/classic";
import "@fullcalendar/react/skeleton.css";
import "@fullcalendar/react/themes/classic/theme.css";
import "./event-calendar.css";

/** A calendar in the colours of the pages. Its options are those of FullCalendar, with one plugin at least. */
export function EventCalendar({ plugins = [], ...options }: CalendarOptions) {
  return (
    <FullCalendar
      plugins={[classicTheme, ...plugins]}
      locale={navigator.language}
      {...options}
    />
  );
}
