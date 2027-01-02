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

import type { Point, PointGroup } from "@/components/charts/iq-chart";
import type { JobResult } from "@/lib/api/jobs";
import type { Measurement, Signal } from "@/lib/api/measurements";

/**
 * Groups the points of a measurement by the outcome that each was told to be, or puts them all in one group if that is not
 * known.
 *
 * @param measurements - all of the job, as a later one may have written another outcome into the same bit
 */
export function groupShots(
  signal: Signal,
  measurement: Measurement,
  measurements: Measurement[],
  result: JobResult,
): PointGroup[] {
  const points = signal.i.map((i, place): Point => [i, signal.q[place]]);
  const shots = findOutcomes(signal, measurement, measurements, result);
  if (!shots) return [{ name: "Shots", points }];
  const bit = BigInt(measurement.clbit);
  return [0n, 1n].map((outcome) => ({
    name: `Outcome ${outcome}`,
    points: points.filter(
      (_, place) =>
        ((BigInt(shots[place * signal.stride]) >> bit) & 1n) === outcome,
    ),
  }));
}

/** The bits of each shot, if they say what this measurement came to. */
function findOutcomes(
  signal: Signal,
  measurement: Measurement,
  measurements: Measurement[],
  result: JobResult,
): string[] | undefined {
  const sameBit = measurements.filter(
    ({ circuit_index, clbit }) =>
      circuit_index === measurement.circuit_index &&
      clbit === measurement.clbit,
  );
  const last = sameBit[sameBit.length - 1];
  if ((result.meas_level ?? 2) < 2 || last?.name !== measurement.name) return;
  const memory = result.memory as unknown as string[][];
  const shots = memory[measurement.circuit_index];
  return shots?.length === signal.count ? shots : undefined;
}
