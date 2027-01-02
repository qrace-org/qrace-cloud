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

import type { TaskType } from "@/lib/api/bookings";

/** What a booking can be for, by the name of the choice. */
export const USES: Record<string, { text: string; taskTypes: TaskType[] }> = {
  jobs: { text: "Jobs", taskTypes: ["ordinary"] },
  calibration: { text: "Calibration", taskTypes: ["calibration"] },
  both: {
    text: "Jobs and calibration",
    taskTypes: ["ordinary", "calibration"],
  },
};

/** Writes what a booking is for, as "Jobs and calibration". */
export function formatTaskTypes(taskTypes: TaskType[]): string {
  const use = Object.values(USES).find(
    (use) =>
      use.taskTypes.length === taskTypes.length &&
      use.taskTypes.every((kind) => taskTypes.includes(kind)),
  );
  return use?.text ?? "";
}
