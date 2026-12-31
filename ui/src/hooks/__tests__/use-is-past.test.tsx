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

import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { useIsPast } from "../use-is-past";

afterEach(() => vi.useRealTimers());

it("turns true as the time comes", () => {
  vi.useFakeTimers({ now: new Date("2027-01-01T10:00:00Z") });
  const { result } = renderHook(() => useIsPast("2027-01-01T10:30:00Z"));

  act(() => vi.advanceTimersByTime(29 * 60_000));
  expect(result.current).toBe(false);
  act(() => vi.advanceTimersByTime(60_000));
  expect(result.current).toBe(true);
});
