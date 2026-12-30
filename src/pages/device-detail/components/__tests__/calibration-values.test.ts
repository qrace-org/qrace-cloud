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


import { describe, expect, it } from "vitest";
import type { Qubit } from "@/lib/api/devices";
import {
  calculateMedian,
  formatValue,
  getMeasuredProperties,
  getPoints,
} from "../calibration-values";

describe("getPoints", () => {
  it("gives what was measured in the units to show", () => {
    const date = "2027-01-01T00:00:00Z";
    const qubits: Qubit[] = [
      { name: "q12", frequency: { value: 4_511_548_361, unit: "Hz", date } },
      { name: "q13", frequency: null },
    ];

    const [measured, missing] = getPoints(qubits, "frequency");

    expect(measured).toMatchObject({ index: 0, name: "q12", date });
    expect(formatValue(measured)).toBe("4.512 GHz");
    expect(formatValue(missing)).toBe("Not measured");
  });

  it("leaves a unit that it does not know", () => {
    const [point] = getPoints(
      [{ readout_assignment_error: { value: 0.0213, unit: "" } }],
      "readout_assignment_error",
    );

    expect(formatValue(point)).toBe("0.0213");
  });
});

describe("calculateMedian", () => {
  it("finds the middle T1 of those that were measured", () => {
    const median = calculateMedian(makeT1s([10e-6, 9e-6, 100e-6, null]), "t1_decoherence");

    expect(formatValue(median!)).toBe("10 µs");
  });

  it("takes the mean of the two middle T1s of an even count", () => {
    const median = calculateMedian(makeT1s([4e-6, 30e-6, 2e-6, 20e-6]), "t1_decoherence");

    expect(formatValue(median!)).toBe("12 µs");
  });

  it("finds none if nothing was measured", () => {
    expect(calculateMedian(makeT1s([null]), "t1_decoherence")).toBeUndefined();
  });
});

it("finds the properties that were measured", () => {
  expect(getMeasuredProperties(makeT1s([null, 1e-6]))).toEqual(["t1_decoherence"]);
});

function makeT1s(values: (number | null)[]): Qubit[] {
  return values.map((value) => ({
    t1_decoherence: value === null ? null : { value, unit: "s" },
  }));
}
