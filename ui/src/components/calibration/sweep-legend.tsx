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

import { getSeriesColor } from "@/components/charts/style";
import { cn } from "@/lib/utils";
import { describeLine, type Line } from "./sweep-lines";

/** Says what the dots and the lines of a sweep are. */
export function SweepLegend({ lines, isFoundShown }: Props) {
  const isFitted = lines.some(({ fitted }) => fitted);

  return (
    <ul className="flex flex-wrap gap-x-4 gap-y-1 [&>li]:flex [&>li]:items-center [&>li]:gap-1.5">
      {lines.length === 1 ? (
        <li>
          <span
            className={cn(
              "h-2 w-2 rounded-full",
              isFitted ? "bg-foreground/50" : "bg-chart-1",
            )}
          />
          Measured
        </li>
      ) : (
        lines.map((line, index) => (
          <li key={index}>
            <span
              className={cn(
                "h-2 w-2 rounded-full bg-current",
                getSeriesColor(index),
              )}
            />
            <span>{describeLine(line)}</span>
          </li>
        ))
      )}
      {isFitted && (
        <li>
          <span
            className={cn(
              "h-0.5 w-4",
              lines.length === 1 ? "bg-chart-1" : "bg-muted-foreground",
            )}
          />
          Fit
        </li>
      )}
      {isFoundShown && (
        <li>
          <span className="h-3 border-l border-dashed border-foreground" />
          Result
        </li>
      )}
    </ul>
  );
}

interface Props {
  lines: Line[];
  /** Whether the value that was found is marked. */
  isFoundShown: boolean;
}
