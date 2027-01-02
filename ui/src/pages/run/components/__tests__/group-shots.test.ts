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

import { expect, it } from "vitest";
import type { JobResult } from "@/lib/api/jobs";
import type { Measurement, Signal } from "@/lib/api/measurements";
import { groupShots } from "../group-shots";

const SIGNAL: Signal = { i: [1, 2], q: [3, 4], count: 4, stride: 2 };
const RESULT = makeResult(2, [["0x2", "0x0", "0x0", "0x0"]]);
const FIRST = makeMeasurement("circuit0_measurement0");
const SECOND = makeMeasurement("circuit0_measurement1");

it("parts the shots that are given by their outcome", () => {
  const groups = groupShots(SIGNAL, FIRST, [FIRST], RESULT);

  expect(groups).toEqual([
    { name: "Outcome 0", points: [[2, 4]] },
    { name: "Outcome 1", points: [[1, 3]] },
  ]);
});

it("does not take the outcome of a later measurement for that of an earlier one", () => {
  const groups = groupShots(SIGNAL, FIRST, [FIRST, SECOND], RESULT);

  expect(groups.map(({ name }) => name)).toEqual(["Shots"]);
});

it("has one group if no outcomes were asked for", () => {
  const result = makeResult(1, [[[[1, 2]]]]);

  const groups = groupShots(SIGNAL, FIRST, [FIRST], result);

  expect(groups.map(({ name }) => name)).toEqual(["Shots"]);
});

/** A measurement into the second bit of the first circuit. */
function makeMeasurement(name: string): Measurement {
  return { name, circuit: "bell", circuit_index: 0, qubit: "q0", clbit: 1 };
}

function makeResult(meas_level: number, memory: unknown): JobResult {
  return { meas_level, memory: memory as JobResult["memory"] };
}
