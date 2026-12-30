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


import type { Device } from "@/lib/api/devices";
import { cn } from "@/lib/utils";
import {
  formatValue,
  PARAMETERS,
  type Point,
  type Parameter,
} from "./parameter-values";
import { PointTooltip } from "./point-tooltip";

// one step between two qubits is 1, and the drawing is as large as there is room for
const RADIUS = 0.3;
const MIN_WIDTH = 4;
const MIN_HEIGHT = 3;
// the number on a qubit can be read up to this strength, light and dark
const MIN_STRENGTH = 0.12;
const MAX_STRENGTH = 0.55;

/** Draws the qubits of a chip where they are, with the couplers between them. The larger a value, the stronger the colour of its qubit. */
export function ChipMap({ device, parameter, points = [] }: Props) {
  const places = getPlaces(device);
  const width = Math.max(MIN_WIDTH, ...places.map(({ x }) => x + 1));
  const height = Math.max(MIN_HEIGHT, ...places.map(({ y }) => y + 1));
  const left = (Math.max(...places.map(({ x }) => x)) - width) / 2;
  const top = (Math.max(...places.map(({ y }) => y)) - height) / 2;
  const measured = points
    .filter(({ value }) => value !== undefined)
    .sort((a, b) => a.value! - b.value!);

  return (
    <figure className="grid gap-4">
      <svg
        viewBox={`${left} ${top} ${width} ${height}`}
        className="h-[55vh] w-full"
        role="group"
        aria-label={
          parameter
            ? `${PARAMETERS[parameter]} of each qubit`
            : `The qubits of ${device.name}`
        }
      >
        {getCouplers(device).map(([one, other]) => (
          <line
            key={`${one}-${other}`}
            x1={places[one].x}
            y1={places[one].y}
            x2={places[other].x}
            y2={places[other].y}
            className="stroke-muted-foreground"
            strokeWidth={0.04}
          />
        ))}
        {places.map(({ x, y }, index) => {
          const point = points[index] ?? { index, name: "", unit: "" };
          return (
            <PointTooltip key={index} point={point} parameter={parameter}>
              <g
                tabIndex={0}
                role="img"
                aria-label={
                  parameter
                    ? `Qubit ${index}: ${formatValue(point)}`
                    : `Qubit ${index}`
                }
                transform={`translate(${x} ${y})`}
                className="outline-none [&:focus-visible>.mark]:stroke-foreground [&:focus-visible>.mark]:[stroke-width:0.05]"
              >
                <circle r={RADIUS} className="fill-card" />
                <circle
                  r={RADIUS}
                  className={cn(
                    "mark fill-primary stroke-primary",
                    point.value === undefined && "fill-none stroke-border",
                  )}
                  fillOpacity={getStrength(point, measured)}
                  strokeWidth={0.02}
                />
                <text
                  className="fill-foreground font-semibold"
                  fontSize={0.22}
                  textAnchor="middle"
                  dominantBaseline="central"
                >
                  {index}
                </text>
              </g>
            </PointTooltip>
          );
        })}
      </svg>
      {measured.length > 0 && (
        <figcaption className="flex items-center justify-center gap-3 text-xs text-muted-foreground">
          {formatValue(measured[0])}
          <span className="h-2 w-32 rounded-full border bg-gradient-to-r from-primary/[0.12] to-primary/[0.55]" />
          {formatValue(measured[measured.length - 1])}
        </figcaption>
      )}
    </figure>
  );
}

interface Props {
  device: Device;
  /** What was measured, if anything was. */
  parameter?: Parameter;
  points?: Point[];
}

/** Places each qubit in a row and a column of the drawing. The first row is at the bottom, as on the chip. */
function getPlaces({ coordinates, number_of_qubits }: Device) {
  const columns = getSortedUnique(coordinates.map(([x]) => x));
  const rows = getSortedUnique(coordinates.map(([, y]) => y)).reverse();
  return Array.from({ length: number_of_qubits }, (_, index) => {
    const place = coordinates[index];
    // a chip that does not say where its qubits are has them in a line
    if (!place) return { x: index, y: 0 };
    return { x: columns.indexOf(place[0]), y: rows.indexOf(place[1]) };
  });
}

/** Finds each pair of qubits once, though a gate may work both ways. */
function getCouplers({ coupling_map, number_of_qubits }: Device) {
  const isNew = ([one, other]: number[], index: number) =>
    coupling_map.findIndex(
      ([a, b]) =>
        (a === one && b === other) || (a === other && b === one),
    ) === index;
  return coupling_map.filter(
    (pair, index) =>
      pair.every((qubit) => qubit < number_of_qubits) && isNew(pair, index),
  );
}

/** Finds how strong the colour of a qubit is, between the smallest value and the largest. */
function getStrength({ value }: Point, measured: Point[]): number {
  if (value === undefined) return 0;
  const min = measured[0].value!;
  const range = measured[measured.length - 1].value! - min;
  const part = range === 0 ? 1 : (value - min) / range;
  return MIN_STRENGTH + part * (MAX_STRENGTH - MIN_STRENGTH);
}

function getSortedUnique(values: number[]): number[] {
  return [...new Set(values)].sort((a, b) => a - b);
}
