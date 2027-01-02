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
import { render, screen, within } from "@testing-library/react";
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
  is_calibration_allowed: true,
};
const PERSONAL = { id: "p0", name: "grace@example.com", is_personal: true, is_active: true, qpu_seconds: 60 };
const TEAM = { id: "p1", name: "Team", is_personal: false, is_active: true, qpu_seconds: 60 };
const ANSWERS = {
  "/me": { id: "grace", is_admin: false, may_calibrate: [] as string[] },
  "/devices/loke": DEVICE,
  "/devices/loke/booking-rules": RULES,
  "/devices/loke/bookings": { data: [] as object[] },
  "/projects": { data: [PERSONAL] },
};

/** What the page has sent to be made. */
const bodies: object[] = [];

beforeEach(() => {
  Settings.defaultLocale = "en-US";
  answer(ANSWERS);
});

it.each([
  ["offline", { is_online: false }],
  ["disabled", { is_switched_off: true }],
])("says that a chip that is %s cannot be booked", async (state, change) => {
  answer({ ...ANSWERS, "/devices/loke": { ...DEVICE, ...change } });
  renderPage();

  expect(await screen.findByText(`Chip ${state}`)).toBeVisible();
  expect(screen.queryByRole("button", { name: "New booking" })).not.toBeInTheDocument();
});

it("tells the rules, and sends nothing that breaks them", async () => {
  renderPage();
  await userEvent.click(await screen.findByRole("button", { name: "New booking" }));

  await userEvent.click(screen.getByRole("button", { name: "About the rules" }));
  expect(await screen.findByRole("tooltip")).toHaveTextContent(
    "2 min to 6 hOne booking per day (UTC)Max 30 days aheadOpen to others after 15 min idle",
  );
  await userEvent.clear(screen.getByLabelText("Duration"));
  await userEvent.type(screen.getByLabelText("Duration"), "1");
  await userEvent.click(screen.getByRole("button", { name: "Book" }));

  expect(await screen.findByText("Min 2 min")).toBeVisible();
  expect(fetch.mock.calls.some(([{ method }]) => method === "POST")).toBe(false);
});

it("does not offer to cancel a booking that has begun", async () => {
  const now = DateTime.now();
  const booking = {
    id: "1",
    user_id: "grace",
    starts_at: now.minus({ minutes: 1 }).toUTC().toISO(),
    ends_at: now.plus({ minutes: 1 }).toUTC().toISO(),
    task_types: ["ordinary"],
  };
  answer({ ...ANSWERS, "/devices/loke/bookings": { data: [booking] } });
  renderPage();

  await userEvent.click((await screen.findAllByText("You"))[0]);

  expect(await screen.findByRole("heading", { name: "Booking" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "Cancel booking" })).not.toBeInTheDocument();
});

it("books for a project, of those that have time", async () => {
  const over = { ...TEAM, id: "p2", name: "Over", qpu_seconds: 0 };
  answer({ ...ANSWERS, "/projects": { data: [PERSONAL, TEAM, over] } });
  renderPage();
  await userEvent.click(await screen.findByRole("button", { name: "New booking" }));

  screen.getByRole("combobox", { name: "For" }).focus();
  await userEvent.keyboard("{Enter}");
  const options = (await screen.findAllByRole("option")).map(({ textContent }) => textContent);
  await userEvent.keyboard("{ArrowDown}{Enter}");
  await userEvent.click(screen.getByRole("button", { name: "Book" }));

  expect(options).toEqual(["You", "Team"]);
  await vi.waitFor(() => expect(bodies).toHaveLength(1));
  expect(bodies[0]).toMatchObject({ scope: "project", project_id: "p1" });
});

it("does not ask for whom to book if one has no project with others", async () => {
  renderPage();
  await userEvent.click(await screen.findByRole("button", { name: "New booking" }));

  expect(screen.getByLabelText("Start")).toBeVisible();
  expect(screen.queryByRole("combobox", { name: "For" })).not.toBeInTheDocument();
});

it("names one's own project on its bookings, and says of others that they are for one", async () => {
  const data = [
    { ...makeBooking(1), scope: "project", project_id: "p1" },
    { ...makeBooking(3), scope: "project" },
    { ...makeBooking(5), scope: "individual" },
  ];
  answer({
    ...ANSWERS,
    "/projects": { data: [PERSONAL, { ...TEAM, is_encrypted: true }] },
    "/devices/loke/bookings": { data },
  });
  renderPage();

  await userEvent.click((await screen.findAllByText("Project"))[0]);
  expect(await screen.findByRole("dialog")).toHaveTextContent("ProjectPrivate");
  await userEvent.keyboard("{Escape}");
  expect(screen.getAllByText("Booked")[0]).toBeVisible();
  await userEvent.click(screen.getAllByText("Team")[0]);

  const panel = await screen.findByRole("dialog");
  expect(panel).toHaveTextContent("ProjectTeam");
  expect(within(panel).getByRole("img", { name: "Encrypted" })).toBeVisible();
  expect(panel).not.toHaveTextContent("User");
});

it("books for calibration with a reason, if one has leave", async () => {
  answer({ ...ANSWERS, "/me": { ...ANSWERS["/me"], may_calibrate: ["loke"] } });
  renderPage();
  await userEvent.click(await screen.findByRole("button", { name: "New booking" }));

  screen.getByRole("combobox", { name: "Type" }).focus();
  await userEvent.keyboard("{Enter}");
  const options = (await screen.findAllByRole("option")).map(({ textContent }) => textContent);
  await userEvent.keyboard("{ArrowDown}{Enter}");
  await userEvent.click(screen.getByRole("button", { name: "Book" }));
  expect(await screen.findByText("Required")).toBeVisible();
  expect(bodies).toEqual([]);
  await userEvent.type(screen.getByLabelText("Reason"), "Drift");
  await userEvent.click(screen.getByRole("button", { name: "Book" }));

  expect(options).toEqual(["Jobs", "Calibration", "Jobs and calibration"]);
  await vi.waitFor(() => expect(bodies).toHaveLength(1));
  expect(bodies[0]).toMatchObject({ task_types: ["calibration"], reason: "Drift" });
});

it.each([
  ["one has no leave for this chip", ["thor"], true],
  ["the laboratory does not allow it", ["loke"], false],
])("does not offer calibration if %s", async (_, may_calibrate, is_calibration_allowed) => {
  answer({
    ...ANSWERS,
    "/me": { ...ANSWERS["/me"], may_calibrate },
    "/devices/loke/booking-rules": { ...RULES, is_calibration_allowed },
  });
  renderPage();
  await userEvent.click(await screen.findByRole("button", { name: "New booking" }));

  expect(screen.getByLabelText("Start")).toBeVisible();
  expect(screen.queryByRole("combobox", { name: "Type" })).not.toBeInTheDocument();
});

it("marks what is for calibration, and what waits for an approval", async () => {
  const data = [
    { ...makeBooking(1), user_id: "grace", task_types: ["calibration"], status: "pending" },
    { ...makeBooking(3), task_types: ["calibration", "ordinary"] },
  ];
  answer({ ...ANSWERS, "/devices/loke/bookings": { data } });
  renderPage();

  expect((await screen.findAllByText("Booked – Calibration"))[0]).toBeVisible();
  await userEvent.click(screen.getAllByText("You – Calibration (pending)")[0]);

  const panel = await screen.findByRole("dialog");
  expect(panel).toHaveTextContent("StatuspendingTypeCalibrationUserYou");
});

it.each([
  [["calibration"], true],
  [["ordinary"], false],
])("lets an administrator cancel one for %s that has begun: %s", async (task_types, isOffered) => {
  const now = DateTime.now();
  const booking = {
    ...makeBooking(0),
    starts_at: now.minus({ minutes: 1 }).toUTC().toISO(),
    ends_at: now.plus({ minutes: 1 }).toUTC().toISO(),
    task_types,
  };
  answer({
    ...ANSWERS,
    "/me": { ...ANSWERS["/me"], id: "root", is_admin: true },
    "/users": { data: [] },
    "/devices/loke/bookings": { data: [booking] },
  });
  renderPage();

  await userEvent.click((await screen.findAllByText(/^Booked/))[0]);

  expect(await screen.findByRole("heading", { name: "Booking" })).toBeVisible();
  expect(screen.queryAllByRole("button", { name: "Cancel booking" })).toHaveLength(isOffered ? 1 : 0);
});

/** Makes a booking of an hour, so many hours into this week. */
function makeBooking(hours: number) {
  const start = DateTime.now().startOf("week").plus({ hours });
  return {
    id: String(hours),
    starts_at: start.toUTC().toISO(),
    ends_at: start.plus({ hours: 1 }).toUTC().toISO(),
    task_types: ["ordinary"],
    status: "approved",
  };
}

/** Has the cloud answer each path with its data. */
function answer(answers: Record<string, unknown>) {
  bodies.length = 0;
  fetch.mockReset().mockImplementation(async (request) => {
    const { url, method } = request;
    if (method === "POST") {
      bodies.push(await request.json());
      return Response.json(makeBooking(1));
    }
    const path = new URL(url, "http://localhost").pathname.replace("/api/v1", "");
    return Response.json(answers[path]);
  });
}

function renderPage() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={["/chips/loke/bookings"]}>
        <Suspense>
          <Routes>
            <Route path="/chips/:name/bookings" element={<BookingsPage />} />
          </Routes>
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
