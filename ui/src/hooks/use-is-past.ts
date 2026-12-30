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

/** Whether a time in ISO 8601 has come, which turns true as it does. */
export function useIsPast(time: string): boolean {
  const [isPast, setIsPast] = useState(false);

  useEffect(() => {
    const left = DateTime.fromISO(time).diffNow().toMillis();
    setIsPast(left <= 0);
    const timer = setTimeout(() => setIsPast(true), Math.max(left, 0));
    return () => clearTimeout(timer);
  }, [time]);

  return isPast;
}
