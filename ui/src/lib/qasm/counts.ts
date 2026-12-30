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

import type { JobResult } from "@/lib/api/jobs";

/** How often each outcome of a circuit came up, by outcome. */
export interface CircuitCounts {
  name: string;
  counts: OutcomeCount[];
}

export interface OutcomeCount {
  /** The bits, the first one rightmost. */
  outcome: string;
  count: number;
  /** The part of all shots that had it, from 0 to 1. */
  share: number;
}

/** Counts the outcomes of each circuit of a result. There are none if it has no bits, but points or signals. */
export function getCircuitCounts(result: JobResult): CircuitCounts[] {
  if (!result.circuits || (result.meas_level ?? 2) < 2) return [];
  const memory = result.memory as unknown as string[][];
  return result.circuits.map(({ name, num_clbits }, index) => ({
    name,
    counts: countOutcomes(memory[index] ?? [], num_clbits),
  }));
}

/**
 * Counts the outcomes of the shots of a circuit.
 *
 * @param shots - the bits of each shot in hexadecimal, such as "0x3"
 * @param bitCount - how many bits the circuit has
 * @returns those that came up, in order
 */
export function countOutcomes(
  shots: string[],
  bitCount: number,
): OutcomeCount[] {
  const counts = new Map<string, number>();
  for (const shot of shots) {
    const outcome = BigInt(shot).toString(2).padStart(bitCount, "0");
    counts.set(outcome, (counts.get(outcome) ?? 0) + 1);
  }
  return [...counts.keys()].sort().map((outcome) => {
    const count = counts.get(outcome)!;
    return { outcome, count, share: count / shots.length };
  });
}
