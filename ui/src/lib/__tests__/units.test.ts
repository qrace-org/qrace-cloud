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
import { formatMeasured, formatQuantity } from "../units";

it.each([
  [4.512e9, "Hz", "4.512 GHz"],
  [-210e6, "Hz", "-210 MHz"],
  [2.5e-5, "s", "25 µs"],
  [0, "s", "0 s"],
  [0.0123, "", "0.0123"],
  [271.99, "°", "272°"],
  [-7.8143e-10, "", "-7.814E-10"],
])("writes %d %s as %s", (value, unit, text) => {
  expect(formatQuantity(value, unit)).toBe(text);
});

it("writes as many digits as the error leaves certain", () => {
  expect(formatMeasured(4.512345678e9, 1200, "Hz")).toBe(
    "4.5123457 GHz ± 1.2 kHz",
  );
  expect(formatMeasured(0.18, 0.0004, "")).toBe("0.1800 ± 0.0004");
  expect(formatMeasured(5e-5, 1e-6, "s")).toBe("50.0 µs ± 1 µs");
});

it("writes a value without an error alone", () => {
  expect(formatMeasured(6.49995e9, null, "Hz")).toBe("6.49995 GHz");
});
