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
import { type Device, getFrames } from "../devices";

const CHIP = {
  qubit_ids: ["q6", "q12"],
  pulse_limits: { max_amplitude: { drive: 0.5 } },
} as unknown as Device;

it("names the frames of a chip as its runner does, without the kinds that no job may play on", () => {
  expect(getFrames(CHIP)).toEqual(["q06_drive", "q12_drive"]);
});

it("finds no frames in a chip that takes no pulses", () => {
  expect(getFrames({ ...CHIP, pulse_limits: null })).toEqual([]);
});
