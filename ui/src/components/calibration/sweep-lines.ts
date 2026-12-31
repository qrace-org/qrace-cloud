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

import type { RecalibrationResult } from "@/lib/api/calibrations";
import { formatCalibrationName } from "@/lib/calibration-names";
import { formatQuantity } from "@/lib/units";

export type Line = NonNullable<
  RecalibrationResult["sweep"]
>["lines"][number];

// a sweep has three lines at most
const LINE_COLORS = ["text-chart-1", "text-chart-2", "text-chart-3"];

/** The class that colours a line of a sweep. */
export function getLineColor(index: number): string {
  return LINE_COLORS[index];
}

/** Writes what sets a line apart, as "State 1". */
export function describeLine({ at }: Line): string {
  return at
    .map(
      ({ name, value, unit }) =>
        `${formatCalibrationName(name)} ${formatQuantity(value, unit, 5)}`,
    )
    .join(", ");
}
