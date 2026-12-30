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


import { DateTime } from "luxon";
import { useEffect, useState } from "react";
import { formatRelative } from "@/lib/time";

const TICK_MILLISECONDS = 30_000;

/** Says how far away a time is, such as "3 min ago", and keeps it right. A hint has the time itself. A time that cannot be read is left out. */
export function RelativeTime({ time, isInText }: Props) {
  const [, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), TICK_MILLISECONDS);
    return () => clearInterval(timer);
  }, []);

  const date = DateTime.fromISO(time);
  if (!date.isValid) return null;
  const text = formatRelative(date);

  return (
    <time dateTime={time} title={date.toLocaleString(DateTime.DATETIME_FULL)}>
      {isInText ? text : capitalize(text)}
    </time>
  );
}

interface Props {
  /** In ISO 8601. */
  time: string;
  /** Whether words stand before it, as in "Last online 3 min ago". */
  isInText?: boolean;
}

function capitalize(text: string): string {
  return text[0].toUpperCase() + text.slice(1);
}
