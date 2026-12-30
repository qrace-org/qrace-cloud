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


import type { ReactElement } from "react";
import { RelativeTime } from "@/components/ui/relative-time";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { formatValue, type Point, PARAMETERS, type Parameter } from "./parameter-values";

/** Tells what was measured of a qubit when its mark in a chart is pointed at, or reached with the keyboard. */
export function PointTooltip({ point, parameter, children }: Props) {
  return (
    <Tooltip delayDuration={0}>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipContent className="border bg-popover p-3 text-sm text-popover-foreground shadow-md">
        <p className="text-muted-foreground">
          Qubit {point.index} {point.name && `(${point.name})`}
        </p>
        {parameter && (
          <p>
            {PARAMETERS[parameter]}: <strong>{formatValue(point)}</strong>
          </p>
        )}
        {point.date && (
          <p className="text-muted-foreground">
            Measured <RelativeTime time={point.date} />
          </p>
        )}
      </TooltipContent>
    </Tooltip>
  );
}

interface Props {
  point: Point;
  /** What was measured, if anything was. */
  parameter?: Parameter;
  /** The mark in the chart. */
  children: ReactElement;
}
