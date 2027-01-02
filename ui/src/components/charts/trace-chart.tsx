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
import { GridRows } from "@visx/grid";
import { useParentSize } from "@visx/responsive";
import { scaleLinear } from "@visx/scale";
import { type KeyboardEvent, type PointerEvent, useState } from "react";
import { choosePrefix, formatQuantity } from "@/lib/units";
import { cn } from "@/lib/utils";
import { AXIS_TEXT, formatTick, getSeriesColor } from "./style";

const HEIGHT = 240;
const MARGIN = { top: 8, right: 16, bottom: 42, left: 52 };
const TICK_COUNT = 4;
/** How far an arrow key goes, as a part of the whole. */
const KEY_STEP = 0.01;

/** Draws signals over time as lines, and writes their values at the time that is pointed at. */
export function TraceChart({ series, step, label }: Props) {
  const { parentRef, width } = useParentSize();
  const [pointed, setPointed] = useState<number>();
  const last = Math.max(...series.map(({ values }) => values.length)) - 1;
  const [prefix, factor] = choosePrefix(last * step, "s");
  const [low, high] = getRange(series.flatMap(({ values }) => values));
  const xScale = scaleLinear<number>({
    domain: [0, last],
    range: [MARGIN.left, Math.max(width - MARGIN.right, MARGIN.left)],
  });
  const yScale = scaleLinear<number>({
    domain: [low, high],
    range: [HEIGHT - MARGIN.bottom, MARGIN.top],
    nice: true,
  });

  function selectPlace(place: number) {
    setPointed(Math.min(Math.max(Math.round(place), 0), last));
  }

  function handlePointerMove(event: PointerEvent<SVGSVGElement>) {
    const { left } = event.currentTarget.getBoundingClientRect();
    selectPlace(xScale.invert(event.clientX - left));
  }

  function handleKeyDown(event: KeyboardEvent) {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const distance = Math.max(last * KEY_STEP, 1);
    const direction = event.key === "ArrowLeft" ? -1 : 1;
    selectPlace(pointed === undefined ? 0 : pointed + direction * distance);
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
            <line
              x1={xScale(pointed)}
              x2={xScale(pointed)}
              y1={MARGIN.top}
              y2={HEIGHT - MARGIN.bottom}
              className="stroke-muted-foreground"
            />
          )}
          {series.map(({ name, values }, index) => (
            <polyline
              key={name}
              points={values
                .map((value, place) => `${xScale(place)},${yScale(value)}`)
                .join(" ")}
              className={cn("fill-none stroke-current", getSeriesColor(index))}
              strokeWidth={1}
              strokeOpacity={0.7}
              strokeLinejoin="round"
            />
          ))}
          <AxisBottom
            scale={xScale}
            top={HEIGHT - MARGIN.bottom}
            numTicks={TICK_COUNT}
            tickFormat={(value) => formatTick((Number(value) * step) / factor)}
            label={`Time (${prefix}s)`}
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
            tickLabelProps={AXIS_TEXT}
            hideTicks
            hideAxisLine
          />
        </svg>
      </div>
      <figcaption className="flex min-h-4 flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
        {pointed !== undefined && (
          <strong className="tabular-nums text-foreground">
            {formatQuantity(pointed * step, "s")}
          </strong>
        )}
        {series.map(({ name, values }, index) => (
          <span key={name} className="flex items-center gap-1.5 tabular-nums">
            <span
              className={cn("h-0.5 w-4 bg-current", getSeriesColor(index))}
            />
            {name}
            {pointed !== undefined && (
              <span className="text-foreground">
                {formatQuantity(values[pointed], "")}
              </span>
            )}
          </span>
        ))}
      </figcaption>
    </figure>
  );
}

interface Props {
  series: { name: string; values: number[] }[];
  /** The seconds between two values. */
  step: number;
  /** What the chart shows, for those who do not see it. */
  label: string;
}

/** The lowest and the highest of numbers that may be too many to be the arguments of a function. */
function getRange(numbers: number[]): [low: number, high: number] {
  return numbers.reduce<[number, number]>(
    ([low, high], number) => [Math.min(low, number), Math.max(high, number)],
    [Infinity, -Infinity],
  );
}
