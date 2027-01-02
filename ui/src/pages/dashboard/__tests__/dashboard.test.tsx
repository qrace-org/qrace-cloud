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

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, within } from "@testing-library/react";
import { Suspense } from "react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { DashboardPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const CHIP = { number_of_qubits: 5, waiting_jobs: 1, is_online: true };
const BOOKING = {
  id: "1",
  user_id: "grace",
  starts_at: "2999-01-02T10:00:00Z",
  ends_at: "2999-01-02T11:00:00Z",
  task_types: ["ordinary"],
};
const JOBS = [1, 2, 3, 4, 5, 6].map((id) => ({
  job_id: `${id}`,
  circuit_name: `circuit ${id}`,
  device: "loke",
  status: "successful",
  created_at: "2026-01-01T00:00:00Z",
}));
/** What the cloud answers, by the address after `/api/v1`. It refuses all others. */
let answers: Record<string, unknown>;

beforeEach(() => {
  answers = {
    "/me": { id: "grace" },
    "/projects": {
      data: [{ id: "1", name: "grace", is_personal: true, is_active: true }],
    },
    "/devices": {
      data: [
        { ...CHIP, name: "aurora", is_online: false },
        { ...CHIP, name: "loke" },
        { ...CHIP, name: "thor" },
      ],
    },
    "/devices/loke/bookings": {
      data: [
        BOOKING,
        {
          ...BOOKING,
          id: "2",
          starts_at: "2026-01-01T10:00:00Z",
          ends_at: "2026-01-01T11:00:00Z",
        },
      ],
    },
    "/devices/thor/bookings": {
      data: [
        {
          ...BOOKING,
          starts_at: "2999-01-01T10:00:00Z",
          ends_at: "2999-01-01T11:00:00Z",
        },
      ],
    },
    "/jobs": { data: JOBS },
  };
  fetch.mockImplementation(async ({ url }) => {
    const answer = answers[new URL(url).pathname.replace("/api/v1", "")];
    return answer
      ? new Response(JSON.stringify(answer))
      : new Response(JSON.stringify({ detail: "offline" }), { status: 503 });
  });
});

it("lists chips, first those that take jobs", async () => {
  renderPage();

  const table = (await screen.findAllByRole("table"))[0];
  const rows = within(table).getAllByRole("row").slice(1);
  expect(rows.map((row) => row.textContent)).toEqual([
    "loke51 jobonline",
    "thor51 jobonline",
    "aurora51 joboffline",
  ]);
});

it("lists one's bookings of all chips that are not over by time, and says which chips did not tell", async () => {
  renderPage();

  expect(await screen.findByText("Not available: aurora")).toBeVisible();
  const items = screen.getAllByRole("listitem");
  expect(items).toHaveLength(2);
  expect(items[0]).toHaveTextContent(/^thor.*Jan 1, 2999/);
  expect(items[1]).toHaveTextContent(/^loke.*Jan 2, 2999/);
});

it("asks each chip for one's own bookings only", async () => {
  renderPage();
  await screen.findByText("Not available: aurora");

  const asked = fetch.mock.calls
    .map(([{ url }]) => new URL(url))
    .filter(({ pathname }) => pathname.endsWith("/bookings"));
  expect(asked.map(({ searchParams }) => searchParams.get("mine"))).toEqual([
    "true",
    "true",
    "true",
  ]);
});

it("says no more than it knows of a chip that is not online", async () => {
  delete answers["/devices/loke/bookings"];
  delete answers["/devices/thor/bookings"];
  renderPage();

  expect(
    await screen.findByText("Not available: aurora, loke, thor"),
  ).toBeVisible();
  expect(screen.queryByText("No bookings")).not.toBeInTheDocument();
});

it("keeps the bookings of a chip that goes offline, and says so", async () => {
  const queryClient = renderPage();
  await screen.findByText("Not available: aurora");

  delete answers["/devices/loke/bookings"];
  await act(() => queryClient.invalidateQueries({ queryKey: ["devices"] }));

  expect(await screen.findByText("May be outdated: loke")).toBeVisible();
  expect(screen.getByText("Not available: aurora")).toBeVisible();
  expect(screen.getAllByRole("listitem")).toHaveLength(2);
});

it("lists the last jobs, which lead to their results", async () => {
  renderPage();

  expect(
    await screen.findByRole("link", { name: "circuit 1" }),
  ).toHaveAttribute("href", "/run?job=1");
  expect(screen.queryByText("circuit 6")).not.toBeInTheDocument();
  expect(screen.getByRole("link", { name: "View all jobs" })).toHaveAttribute(
    "href",
    "/run",
  );
});

it("says what there is none of", async () => {
  Object.assign(answers, { "/devices": { data: [] }, "/jobs": { data: [] } });
  renderPage();

  expect(await screen.findByText("No chips")).toBeVisible();
  expect(screen.getByText("No bookings")).toBeVisible();
  expect(screen.getByText("No jobs")).toBeVisible();
});

it("says so if one has no project", async () => {
  answers["/projects"] = { data: [] };
  renderPage();

  expect(await screen.findByText("No project")).toBeVisible();
});

function renderPage() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter>
        <Suspense>
          <DashboardPage />
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
  return queryClient;
}
