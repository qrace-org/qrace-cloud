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

import { AxisBottom, AxisLeft } from "@visx/axis";
import { GridRows } from "@visx/grid";
import { useParentSize } from "@visx/responsive";
import { scaleLinear } from "@visx/scale";
import { type KeyboardEvent, type PointerEvent, useState } from "react";
import type { RecalibrationResult } from "@/lib/api/calibrations";
import { formatCalibrationName } from "@/lib/calibration-names";
import { choosePrefix, formatQuantity } from "@/lib/units";
import { cn } from "@/lib/utils";
import { SweepLegend } from "./sweep-legend";
import { getLineColor } from "./sweep-lines";

type Sweep = NonNullable<RecalibrationResult["sweep"]>;

const HEIGHT = 220;
const MARGIN = { top: 8, right: 16, bottom: 42, left: 44 };
const TICK_COUNT = 4;
// the keys that go from point to point
const STEPS: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1 };
// visx gives its texts a font and a colour of its own, which are not the page's
const TEXT = {
  className: "fill-muted-foreground text-[11px]",
  fontFamily: "inherit",
  fill: undefined,
};

/** Draws what was measured over a sweep as dots, the curve fitted to it as a line, and where the value is that was found. */
export function SweepChart({ sweep, found, label }: Props) {
  const { parentRef, width } = useParentSize();
  const [pointed, setPointed] = useState<number>();
  const { points, lines, unit } = sweep;
  const name = formatCalibrationName(sweep.name);
  const [prefix, factor] = choosePrefix(
    Math.max(...points.map(Math.abs)),
    unit,
  );
  const values = lines.flatMap(({ measured, fitted }) => [
    ...measured,
    ...(fitted ?? []),
  ]);
  const xScale = scaleLinear<number>({
    domain: [Math.min(...points), Math.max(...points)],
    range: [MARGIN.left, Math.max(width - MARGIN.right, MARGIN.left)],
  });
  const yScale = scaleLinear<number>({
    domain: [Math.min(...values), Math.max(...values)],
    range: [HEIGHT - MARGIN.bottom, MARGIN.top],
    nice: true,
  });

  function handlePointerMove(event: PointerEvent<SVGSVGElement>) {
    const { left } = event.currentTarget.getBoundingClientRect();
    setPointed(findNearest(points, xScale.invert(event.clientX - left)));
  }

  function handleKeyDown(event: KeyboardEvent) {
    const step = STEPS[event.key];
    if (!step) return;
    event.preventDefault();
    const next = pointed === undefined ? 0 : pointed + step;
    setPointed(Math.min(Math.max(next, 0), points.length - 1));
  }

  return (
    <figure className="grid grid-cols-1 gap-2">
      <div ref={parentRef} className="w-full" style={{ height: HEIGHT }}>
        <svg
          width={width}
          height={HEIGHT}
          role="img"
          aria-label={label}
          onPointerMove={handlePointerMove}
          onPointerLeave={() => setPointed(undefined)}
          tabIndex={0}
          onKeyDown={handleKeyDown}
          onBlur={() => setPointed(undefined)}
          className="rounded-md focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <GridRows
            scale={yScale}
            numTicks={TICK_COUNT}
            left={MARGIN.left}
            width={Math.max(width - MARGIN.left - MARGIN.right, 0)}
            className="[&_line]:stroke-border"
          />
          {pointed !== undefined && (
            <VerticalLine x={xScale(points[pointed])} className="stroke-border" />
          )}
          {found !== undefined && (
            <VerticalLine
              x={xScale(found)}
              strokeDasharray="4 3"
              className="stroke-foreground"
            />
          )}
          {lines.map(({ measured, fitted }, index) => (
            <g key={index} className={getLineColor(index)}>
              {/* without a curve, a thin line leads the eye from dot to dot */}
              <polyline
                points={(fitted ?? measured)
                  .map((y, place) => `${xScale(points[place])},${yScale(y)}`)
                  .join(" ")}
                className="fill-none stroke-current"
                strokeWidth={fitted ? 2 : 1}
                strokeOpacity={fitted ? 1 : 0.5}
              />
              {measured.map((y, place) => (
                <circle
                  key={place}
                  cx={xScale(points[place])}
                  cy={yScale(y)}
                  r={place === pointed ? 4 : 2.5}
                  className={cn(
                    fitted && lines.length === 1
                      ? "fill-foreground/50"
                      : "fill-current",
                  )}
                />
              ))}
            </g>
          ))}
          <AxisBottom
            scale={xScale}
            top={HEIGHT - MARGIN.bottom}
            numTicks={TICK_COUNT}
            tickFormat={(value) => formatTick(Number(value) / factor)}
            label={unit ? `${name} (${prefix}${unit})` : name}
            labelProps={TEXT}
            labelOffset={8}
            tickLabelProps={TEXT}
            hideTicks
            axisLineClassName="stroke-border"
          />
          <AxisLeft
            scale={yScale}
            left={MARGIN.left}
            numTicks={TICK_COUNT}
            tickFormat={(value) => formatTick(Number(value))}
            tickLabelProps={TEXT}
            hideTicks
            hideAxisLine
          />
        </svg>
      </div>
      <figcaption className="flex min-h-4 flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
        {pointed === undefined ? (
          <SweepLegend lines={lines} isFoundShown={found !== undefined} />
        ) : (
          <PointedValues sweep={sweep} place={pointed} />
        )}
      </figcaption>
    </figure>
  );
}

interface Props {
  sweep: Sweep;
  /** Where on the sweep the value is that was found, if it is on it. */
  found?: number;
  /** What the chart shows, for those who do not see it. */
  label: string;
}

/** Writes what was measured at a point. */
function PointedValues({ sweep, place }: PointedProps) {
  return (
    <span
      role="status"
      className="flex flex-wrap items-center gap-x-4 tabular-nums text-foreground"
    >
      <strong>{formatQuantity(sweep.points[place], sweep.unit, 6)}</strong>
      {sweep.lines.map(({ measured }, index) => (
        <span key={index} className="flex items-center gap-1.5">
          {sweep.lines.length > 1 && (
            <span
              className={cn(
                "h-2 w-2 rounded-full bg-current",
                getLineColor(index),
              )}
            />
          )}
          {formatQuantity(measured[place], "")}
        </span>
      ))}
    </span>
  );
}

interface PointedProps {
  sweep: Sweep;
  place: number;
}

/** A line across the height of the chart. */
function VerticalLine({ x, strokeDasharray, className }: VerticalLineProps) {
  return (
    <line
      x1={x}
      x2={x}
      y1={MARGIN.top}
      y2={HEIGHT - MARGIN.bottom}
      strokeDasharray={strokeDasharray}
      className={className}
    />
  );
}

interface VerticalLineProps {
  x: number;
  strokeDasharray?: string;
  className: string;
}

/** Writes a number of an axis. */
function formatTick(value: number): string {
  return value.toLocaleString("en", { maximumSignificantDigits: 5 });
}

/** The place of the number that is nearest to another. */
function findNearest(numbers: number[], wanted: number): number {
  let nearest = 0;
  for (const [place, number] of numbers.entries()) {
    if (Math.abs(number - wanted) < Math.abs(numbers[nearest] - wanted)) {
      nearest = place;
    }
  }
  return nearest;
}
