// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

/** How the numbers and the label of an axis are written: visx gives them a font and a colour that are not the page's. */
export const AXIS_TEXT = {
  className: "fill-muted-foreground text-[11px]",
  fontFamily: "inherit",
  fill: undefined,
};

const SERIES_COLORS = ["text-chart-1", "text-chart-2", "text-chart-3"];

/** The class that colours a line or a group of points, by its place among the others. */
export function getSeriesColor(index: number): string {
  return SERIES_COLORS[index];
}

/** Writes a number of an axis. */
export function formatTick(value: number): string {
  return value.toLocaleString("en", { maximumSignificantDigits: 5 });
}
