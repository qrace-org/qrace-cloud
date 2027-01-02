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


import { QueryClient } from "@tanstack/react-query";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { watchChanges } from "../events";

/** What a test has in place of the browser's EventSource, to say what the cloud does. */
class FakeEventSource {
  static readonly CLOSED = 2;
  static all: FakeEventSource[] = [];
  readyState = 1;
  onopen = () => {};
  onmessage = (_event: { data: string }) => {};
  onerror = () => {};
  close = vi.fn();

  constructor(readonly address: string) {
    FakeEventSource.all.push(this);
  }
}

let queryClient: QueryClient;
let stop: () => void;

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("EventSource", FakeEventSource);
  FakeEventSource.all = [];
  queryClient = new QueryClient();
  for (const key of ["me", "projects", "devices"]) {
    queryClient.setQueryData([key], []);
  }
  stop = watchChanges(queryClient);
  FakeEventSource.all[0].onopen();
});

afterEach(() => {
  stop();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

it("asks again for what a change names, and for nothing else", () => {
  FakeEventSource.all[0].onmessage({
    data: JSON.stringify({ kind: "device", name: "sim_2q" }),
  });

  expect(findStale()).toEqual(["devices"]);
});

it("asks again for the bookings of the chip that a change names", () => {
  for (const name of ["sim_2q", "loke"]) {
    queryClient.setQueryData(["devices", name, "bookings"], []);
  }

  FakeEventSource.all[0].onmessage({
    data: JSON.stringify({ kind: "booking", device: "loke" }),
  });

  const queries = queryClient.getQueryCache().findAll({
    predicate: ({ state }) => state.isInvalidated,
  });
  expect(queries.map(({ queryKey }) => queryKey)).toEqual([["devices", "loke", "bookings"]]);
});

it("reads a file again after a change of its content, but not the list of files", () => {
  for (const key of [["files", "1"], ["file-content", "5"], ["file-content", "6"]]) {
    queryClient.setQueryData(key, "");
  }

  FakeEventSource.all[0].onmessage({
    data: JSON.stringify({ kind: "file", project_id: "1", id: "5", revision: 2 }),
  });

  expect(findStale()).toEqual(["file-content"]);
  expect(queryClient.getQueryState(["file-content", "6"])!.isInvalidated).toBe(false);
});

it("asks again how many jobs wait for a chip, but not for its bookings", () => {
  queryClient.setQueryData(["devices", "loke"], {});
  queryClient.setQueryData(["devices", "loke", "bookings"], []);

  FakeEventSource.all[0].onmessage({
    data: JSON.stringify({ kind: "queue", device: "loke" }),
  });

  const queries = queryClient.getQueryCache().findAll({
    predicate: ({ state }) => state.isInvalidated,
  });
  expect(queries.map(({ queryKey }) => queryKey)).toEqual([["devices"], ["devices", "loke"]]);
});

it("asks again how many jobs wait and what time is left when a job changes", () => {
  FakeEventSource.all[0].onmessage({
    data: JSON.stringify({ kind: "job", id: "1" }),
  });

  expect(findStale()).toEqual(["projects", "devices"]);
});

it("asks again for what one may do with each notice", () => {
  FakeEventSource.all[0].onmessage({ data: JSON.stringify({ kind: "notice" }) });

  expect(findStale()).toEqual(["me", "projects"]);
});

it("goes on after a change of a kind that it does not know", () => {
  FakeEventSource.all[0].onmessage({ data: JSON.stringify({ kind: "weather" }) });
  expect(findStale()).toEqual([]);

  FakeEventSource.all[0].onmessage({ data: JSON.stringify({ kind: "project", id: "1" }) });
  expect(findStale()).toEqual(["projects"]);
});

it("asks again for everything when the cloud says so", () => {
  FakeEventSource.all[0].onmessage({
    data: JSON.stringify({ kind: "everything" }),
  });

  expect(findStale()).toEqual(["me", "projects", "devices"]);
});

it("asks again for everything when the browser is connected again", () => {
  FakeEventSource.all[0].onerror();
  expect(findStale()).toEqual([]);

  FakeEventSource.all[0].onopen();

  expect(findStale()).toEqual(["me", "projects", "devices"]);
});

it("connects again after a while if it is refused", () => {
  FakeEventSource.all[0].readyState = FakeEventSource.CLOSED;
  FakeEventSource.all[0].onerror();
  expect(findStale()).toEqual(["me"]);
  expect(FakeEventSource.all).toHaveLength(1);

  vi.advanceTimersByTime(30_000);

  expect(FakeEventSource.all).toHaveLength(2);
});

it("asks again for everything if the first connection was refused", () => {
  stop();
  stop = watchChanges(queryClient);
  FakeEventSource.all[1].readyState = FakeEventSource.CLOSED;
  FakeEventSource.all[1].onerror();
  vi.advanceTimersByTime(30_000);

  FakeEventSource.all[2].onopen();

  expect(findStale()).toEqual(["me", "projects", "devices"]);
});

it("does not listen while the tab is hidden, and then catches up", () => {
  setHidden(true);
  expect(FakeEventSource.all[0].close).toHaveBeenCalled();
  expect(FakeEventSource.all).toHaveLength(1);

  setHidden(false);
  FakeEventSource.all[1].onopen();

  expect(findStale()).toEqual(["me", "projects", "devices"]);
});

it("listens no longer once it is stopped", () => {
  FakeEventSource.all[0].readyState = FakeEventSource.CLOSED;
  FakeEventSource.all[0].onerror();

  stop();
  vi.advanceTimersByTime(30_000);

  expect(FakeEventSource.all[0].close).toHaveBeenCalled();
  expect(FakeEventSource.all).toHaveLength(1);
});

function setHidden(isHidden: boolean) {
  vi.spyOn(document, "hidden", "get").mockReturnValue(isHidden);
  document.dispatchEvent(new Event("visibilitychange"));
}

function findStale(): unknown[] {
  const queries = queryClient.getQueryCache().getAll();
  return queries
    .filter((query) => query.state.isInvalidated)
    .map((query) => query.queryKey[0]);
}
