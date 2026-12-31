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

import type { RecalibrationNode } from "@/lib/api/calibrations";

/** Where a node is drawn: its row from the top, and its place in that row. */
export interface Position {
  row: number;
  column: number;
}

export interface GraphLayout {
  /** Of each node, in the order of the calibration. */
  positions: Position[];
  /** How many nodes each row has. */
  rowSizes: number[];
}

/** Puts each node below all that it depends on. A calibration names those before it, so one pass is enough. */
export function getLayout(nodes: RecalibrationNode[]): GraphLayout {
  const positions: Position[] = [];
  const rowSizes: number[] = [];
  for (const { depends_on } of nodes) {
    const parents = depends_on.flatMap((place) => positions[place] ?? []);
    const row = Math.max(-1, ...parents.map((parent) => parent.row)) + 1;
    const column = rowSizes[row] ?? 0;
    rowSizes[row] = column + 1;
    positions.push({ row, column });
  }
  return { positions, rowSizes };
}

/** The places of the nodes that run after one. */
export function getDependents(
  nodes: RecalibrationNode[],
  place: number,
): number[] {
  return nodes.flatMap(({ depends_on }, index) =>
    depends_on.includes(place) ? index : [],
  );
}
