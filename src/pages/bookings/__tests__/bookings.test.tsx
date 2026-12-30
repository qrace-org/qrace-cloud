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
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DateTime, Settings } from "luxon";
import { Suspense } from "react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { BookingsPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const DEVICE = { name: "loke", is_online: true, is_switched_off: false };
const RULES = {
  min_length: 120,
  max_length: 21600,
  max_per_day: 1,
  max_idle_time: 900,
  max_days_ahead: 30,
};
const ANSWERS = {
  "/me": { id: "grace", is_admin: false },
  "/devices/loke": DEVICE,
  "/devices/loke/booking-rules": RULES,
  "/devices/loke/bookings": { data: [] as object[] },
};

beforeEach(() => {
  Settings.defaultLocale = "en-US";
  answer(ANSWERS);
});

it.each([
  ["offline", { is_online: false }],
  ["switched off", { is_switched_off: true }],
])("says that a chip that is %s cannot be booked", async (state, change) => {
  answer({ ...ANSWERS, "/devices/loke": { ...DEVICE, ...change } });
  renderPage();

  expect(await screen.findByText(new RegExp(`The chip is ${state}\\.`))).toBeVisible();
  expect(screen.queryByRole("button", { name: "New booking" })).not.toBeInTheDocument();
});

it("tells the rules, and sends nothing that breaks them", async () => {
  renderPage();
  await userEvent.click(await screen.findByRole("button", { name: "New booking" }));

  expect(screen.getByText("You may book once a day.")).toBeVisible();
  expect(screen.getByText(/lasts from 2 minutes to 6 hours, and starts within 30 days/)).toBeVisible();
  await userEvent.clear(screen.getByLabelText("Minutes"));
  await userEvent.type(screen.getByLabelText("Minutes"), "1");
  await userEvent.click(screen.getByRole("button", { name: "Book" }));

  expect(await screen.findByText("A booking lasts from 2 minutes to 6 hours.")).toBeVisible();
  expect(fetch.mock.calls.some(([{ method }]) => method === "POST")).toBe(false);
});

it("does not offer to cancel a booking that has begun", async () => {
  const now = DateTime.now();
  const booking = {
    id: "1",
    user_id: "grace",
    starts_at: now.minus({ minutes: 1 }).toUTC().toISO(),
    ends_at: now.plus({ minutes: 1 }).toUTC().toISO(),
  };
  answer({ ...ANSWERS, "/devices/loke/bookings": { data: [booking] } });
  renderPage();

  await userEvent.click((await screen.findAllByText("Yours"))[0]);

  expect(await screen.findByText("It has begun, so it cannot be cancelled.")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Cancel booking" })).not.toBeInTheDocument();
});

/** Has the cloud answer each path with its data. */
function answer(answers: Record<string, unknown>) {
  fetch.mockReset().mockImplementation(async ({ url }) => {
    const path = new URL(url, "http://localhost").pathname.replace("/api/v1", "");
    return Response.json(answers[path]);
  });
}

function renderPage() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={["/devices/loke/bookings"]}>
        <Suspense>
          <Routes>
            <Route path="/devices/:name/bookings" element={<BookingsPage />} />
          </Routes>
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
