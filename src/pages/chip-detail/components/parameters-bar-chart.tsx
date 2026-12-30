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
import { scaleBand, scaleLinear } from "@visx/scale";
import {
  formatValue,
  PARAMETERS,
  type Point,
  type Parameter,
} from "./parameter-values";
import { PointTooltip } from "./point-tooltip";

const MARGIN = { top: 16, right: 8, bottom: 48, left: 72 };
const MIN_QUBIT_WIDTH = 24;
const MAX_BAR_WIDTH = 48;
const TICK_COUNT = 6;
// visx gives its texts a font and a colour of its own, which are not the page's
const TEXT = {
  className: "fill-muted-foreground text-xs",
  fontFamily: "inherit",
  fill: undefined,
};

/** Shows what was measured of each qubit as a bar. A chip with many qubits is scrolled sideways. */
export function ParametersBarChart({ parameter, points }: Props) {
  const { parentRef, width: parentWidth, height } = useParentSize();
  const width = Math.max(
    parentWidth,
    MARGIN.left + MARGIN.right + points.length * MIN_QUBIT_WIDTH,
  );
  const values = points.map(({ value }) => value ?? 0);
  const xScale = scaleBand<number>({
    domain: points.map(({ index }) => index),
    range: [MARGIN.left, width - MARGIN.right],
    padding: 0.2,
  });
  const yScale = scaleLinear<number>({
    // an anharmonicity is below zero
    domain: [Math.min(0, ...values), Math.max(0, ...values)],
    range: [Math.max(height - MARGIN.bottom, MARGIN.top), MARGIN.top],
    nice: true,
  });
  const barWidth = Math.min(xScale.bandwidth(), MAX_BAR_WIDTH);
  const unit = points.find(({ value }) => value !== undefined)?.unit;

  return (
    <div ref={parentRef} className="h-[55vh] w-full overflow-x-auto">
      <svg
        width={width}
        height={height}
        role="group"
        aria-label={`${PARAMETERS[parameter]} of each qubit`}
      >
        <GridRows
          scale={yScale}
          numTicks={TICK_COUNT}
          left={MARGIN.left}
          width={width - MARGIN.left - MARGIN.right}
          className="[&_line]:stroke-border"
        />
        {points.map((point) => (
          <PointTooltip key={point.index} point={point} parameter={parameter}>
            <g
              tabIndex={0}
              role="img"
              aria-label={`Qubit ${point.index}: ${formatValue(point)}`}
              className="outline-none [&:focus-visible>.bar]:stroke-foreground"
            >
              {/* the whole column can be pointed at, as a bar may be small */}
              <rect
                x={xScale(point.index)}
                y={MARGIN.top}
                width={xScale.bandwidth()}
                height={Math.max(height - MARGIN.top - MARGIN.bottom, 0)}
                className="fill-transparent"
              />
              <rect
                x={xScale(point.index)! + (xScale.bandwidth() - barWidth) / 2}
                y={yScale(Math.max(point.value ?? 0, 0))}
                width={barWidth}
                height={Math.abs(yScale(point.value ?? 0) - yScale(0))}
                className="bar fill-primary"
              />
            </g>
          </PointTooltip>
        ))}
        <AxisBottom
          scale={xScale}
          top={height - MARGIN.bottom}
          label="Qubit"
          labelProps={TEXT}
          tickLabelProps={TEXT}
          hideTicks
          axisLineClassName="stroke-border"
        />
        <AxisLeft
          scale={yScale}
          left={MARGIN.left}
          label={unit ? `${PARAMETERS[parameter]} (${unit})` : PARAMETERS[parameter]}
          labelProps={TEXT}
          labelOffset={44}
          tickLabelProps={TEXT}
          numTicks={TICK_COUNT}
          hideTicks
          hideAxisLine
        />
      </svg>
    </div>
  );
}

interface Props {
  parameter: Parameter;
  points: Point[];
}
