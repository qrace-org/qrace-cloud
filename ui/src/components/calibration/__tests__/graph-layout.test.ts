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

import { expect, it } from "vitest";
import type { RecalibrationNode } from "@/lib/api/calibrations";
import { getDependents, getLayout } from "../graph-layout";

const NODES = [[], [0], [1], [1], [2, 0], []].map(
  (depends_on) => ({ depends_on }) as unknown as RecalibrationNode,
);

it("puts a node below all that it depends on", () => {
  const { positions, rowSizes } = getLayout(NODES);

  expect(positions.map(({ row }) => row)).toEqual([0, 1, 2, 2, 3, 0]);
  expect(rowSizes).toEqual([2, 1, 2, 1]);
});

it("puts the nodes of a row beside each other", () => {
  const { positions } = getLayout(NODES);

  expect([positions[2].column, positions[3].column]).toEqual([0, 1]);
});

it("finds what runs after a node", () => {
  expect(getDependents(NODES, 1)).toEqual([2, 3]);
  expect(getDependents(NODES, 5)).toEqual([]);
});
