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
import { countOutcomes, getCircuitCounts } from "../counts";

it("reads shots as bits, the first one rightmost", () => {
  expect(countOutcomes(["0x0", "0x3", "0x3", "0x1"], 2)).toEqual([
    { outcome: "00", count: 1, share: 0.25 },
    { outcome: "01", count: 1, share: 0.25 },
    { outcome: "11", count: 2, share: 0.5 },
  ]);
});

it("counts more bits than a number holds", () => {
  const [{ outcome }] = countOutcomes([`0x1${"0".repeat(20)}`], 81);

  expect(outcome).toBe(`1${"0".repeat(80)}`);
});

it("counts each circuit under its name", () => {
  const counts = getCircuitCounts({
    memory: [["0x1", "0x1"], ["0x0"]] as never,
    meas_level: 2,
    circuits: [
      { name: "bell", num_clbits: 2 },
      { name: "idle", num_clbits: 1 },
    ],
  });

  expect(counts).toEqual([
    { name: "bell", counts: [{ outcome: "01", count: 2, share: 1 }] },
    { name: "idle", counts: [{ outcome: "0", count: 1, share: 1 }] },
  ]);
});

it("counts nothing in points of the IQ plane", () => {
  const counts = getCircuitCounts({
    memory: [[[[0.1, 0.2]]]] as never,
    meas_level: 1,
    circuits: [{ name: "iq", num_clbits: 1 }],
  });

  expect(counts).toEqual([]);
});
