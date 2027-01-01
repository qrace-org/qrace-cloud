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


import { DateTime } from "luxon";
import { expect, it } from "vitest";
import { formatRelative, formatSeconds } from "../time";

it.each([
  [0, "0 h"],
  [30, "30 s"],
  [90, "1.5 min"],
  [7200, "2 h"],
  [5400, "1.5 h"],
])("writes %d seconds as %s", (seconds, text) => {
  expect(formatSeconds(seconds)).toBe(text);
});

it.each([
  [{ seconds: -5 }, "just now"],
  [{ seconds: 5 }, "now"],
  [{ minutes: -5 }, "5 min ago"],
  [{ hours: -1 }, "1 h ago"],
  [{ days: -1 }, "1 day ago"],
  [{ days: -65 }, "2 months ago"],
  [{ days: 3, minutes: 1 }, "in 3 days"],
])("writes a time %j from now as %s", (distance, text) => {
  expect(formatRelative(DateTime.now().plus(distance))).toBe(text);
});
