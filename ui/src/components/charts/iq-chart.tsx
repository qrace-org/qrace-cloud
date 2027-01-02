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

import { AxisBottom, AxisLeft } from "@visx/axis";
import { useParentSize } from "@visx/responsive";
import { scaleLinear } from "@visx/scale";
import { useId } from "react";
import { cn } from "@/lib/utils";
import { AXIS_TEXT, formatTick, getSeriesColor } from "./style";

/** What was measured in a shot: I and Q. */
export type Point = number[];

/** Points that belong together, and what they are. */
export interface PointGroup {
  name: string;
  points: Point[];
}

const HEIGHT = 280;
const MARGIN = { top: 8, right: 16, bottom: 42, left: 52 };
const TICK_COUNT = 4;
/** How much of the chart is left empty around the shots. */
const PADDING = 0.05;

/** Draws the single shots of a qubit in the IQ plane, each group in a colour of its own, and the lines that part them. */
export function IqChart({ groups, boundaries = [], label }: Props) {
  const { parentRef, width } = useParentSize();
  const clipId = useId();
  const plotWidth = Math.max(width - MARGIN.left - MARGIN.right, 0);
  const plotHeight = HEIGHT - MARGIN.top - MARGIN.bottom;
  const points = groups.flatMap(({ points }) => points);
  const [iDomain, qDomain] = getDomains(points, plotWidth / plotHeight);
  const xScale = scaleLinear<number>({
    domain: iDomain,
    range: [MARGIN.left, MARGIN.left + plotWidth],
  });
  const yScale = scaleLinear<number>({
    domain: qDomain,
    range: [MARGIN.top + plotHeight, MARGIN.top],
  });

  return (
    <figure className="grid grid-cols-1 gap-2">
      <div ref={parentRef} className="w-full" style={{ height: HEIGHT }}>
        <svg width={width} height={HEIGHT} role="img" aria-label={label}>
          <clipPath id={clipId}>
            <rect
              x={MARGIN.left}
              y={MARGIN.top}
              width={plotWidth}
              height={plotHeight}
            />
          </clipPath>
          {groups.map(({ name, points }, index) => (
            <g key={name} className={getSeriesColor(index)}>
              {points.map(([i, q], place) => (
                <circle
                  key={place}
                  cx={xScale(i)}
                  cy={yScale(q)}
                  r={2.5}
                  className="fill-current"
                  fillOpacity={0.6}
                />
              ))}
            </g>
          ))}
          <g clipPath={`url(#${clipId})`}>
            {boundaries.map(([start, end], index) => (
              <line
                key={index}
                x1={xScale(start[0])}
                y1={yScale(start[1])}
                x2={xScale(end[0])}
                y2={yScale(end[1])}
                strokeDasharray="4 3"
                className="stroke-foreground"
              />
            ))}
          </g>
          <AxisBottom
            scale={xScale}
            top={HEIGHT - MARGIN.bottom}
            numTicks={TICK_COUNT}
            tickFormat={(value) => formatTick(Number(value))}
            label="I"
            labelProps={AXIS_TEXT}
            labelOffset={8}
            tickLabelProps={AXIS_TEXT}
            hideTicks
            axisLineClassName="stroke-border"
          />
          <AxisLeft
            scale={yScale}
            left={MARGIN.left}
            numTicks={TICK_COUNT}
            tickFormat={(value) => formatTick(Number(value))}
            label="Q"
            labelProps={AXIS_TEXT}
            labelOffset={34}
            tickLabelProps={AXIS_TEXT}
            hideTicks
            axisLineClassName="stroke-border"
          />
        </svg>
      </div>
      <figcaption>
        <ul className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground [&>li]:flex [&>li]:items-center [&>li]:gap-1.5">
          {groups.length > 1 &&
            groups.map(({ name }, index) => (
              <li key={name}>
                <span
                  className={cn(
                    "h-2 w-2 rounded-full bg-current",
                    getSeriesColor(index),
                  )}
                />
                <span>{name}</span>
              </li>
            ))}
          {boundaries.length > 0 && (
            <li>
              <span className="w-4 border-t border-dashed border-foreground" />
              Boundary
            </li>
          )}
        </ul>
      </figcaption>
    </figure>
  );
}

interface Props {
  groups: PointGroup[];
  /** The ends of each line. */
  boundaries?: Point[][];
  /** What the chart shows, for those who do not see it. */
  label: string;
}

/** What I and Q reach over, so that the shots fit and both have the same scale, as a distance means the same in each direction. */
function getDomains(points: Point[], aspect: number): [Point, Point] {
  const [iRange, qRange] = [0, 1].map((axis) => {
    const values = points.map((point) => point[axis]);
    return [Math.min(...values), Math.max(...values)];
  });
  const height = Math.max(
    qRange[1] - qRange[0],
    (iRange[1] - iRange[0]) / (aspect || 1),
  );
  // A single point has no height.
  const half = (height / 2) * (1 + 2 * PADDING) || 1;
  return [
    getDomainAround(iRange, half * aspect),
    getDomainAround(qRange, half),
  ];
}

/** So much at each side of the middle of a range. */
function getDomainAround([low, high]: number[], half: number): Point {
  const middle = (low + high) / 2;
  return [middle - half, middle + half];
}
