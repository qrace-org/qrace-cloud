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

import { QueryClient, QueryObserver } from "@tanstack/react-query";
import { afterEach, expect, it, vi } from "vitest";
import { getNodesQuery, type Recalibration } from "../calibrations";

const fetch = vi.hoisted(() => {
  const fetch = vi.fn();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

afterEach(() => vi.useRealTimers());

it("keeps the steps when an answer fails, and asks until each has ended", async () => {
  vi.useFakeTimers();
  answerWith("started");
  const observer = new QueryObserver(new QueryClient(), getQuery("started"));
  const stop = observer.subscribe(() => undefined);
  await vi.advanceTimersByTimeAsync(100);
  observer.setOptions(getQuery("finished"));

  fetch.mockImplementation(async () => new Response("{}", { status: 502 }));
  await vi.advanceTimersByTimeAsync(5_000);
  const whileItFails = observer.getCurrentResult().data;
  answerWith("finished");
  await vi.advanceTimersByTimeAsync(20_000);
  const atTheEnd = observer.getCurrentResult().data;
  fetch.mockClear();
  await vi.advanceTimersByTimeAsync(20_000);
  stop();

  expect(whileItFails).toEqual([{ status: "started" }]);
  expect(atTheEnd).toEqual([{ status: "finished" }]);
  expect(fetch).not.toHaveBeenCalled();
});

function getQuery(status: Recalibration["status"]) {
  return getNodesQuery("aurora", { id: "8", status } as Recalibration);
}

function answerWith(status: string) {
  fetch.mockImplementation(async () => new Response(JSON.stringify([{ status }])));
}
