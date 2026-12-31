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
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Suspense } from "react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { AdminChipPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const DEVICE = {
  name: "aurora",
  version: "2027.01.12",
  runner_version: "2026.4.2",
  number_of_qubits: 5,
  waiting_jobs: 3,
  is_online: true,
  is_switched_off: false,
};
const NEXT = {
  id: "9",
  status: "scheduled",
  due_at: "2999-01-01T00:00:00Z",
  started_at: null,
  ended_at: null,
  interval: 86_400,
  is_cancel_requested: false,
  nodes: [],
};
const RUNS = [
  NEXT,
  {
    ...NEXT,
    id: "8",
    recipe: "readout",
    status: "started",
    started_at: "2026-12-01T10:00:00Z",
    nodes: [
      {
        name: "resonator_spectroscopy",
        status: "finished",
        elements: ["q1", "q2"],
        failed: ["q2"],
      },
      {
        name: "readout_frequency",
        status: "started",
        elements: ["q1"],
        failed: [],
      },
      { name: "t1", status: "scheduled", elements: [], failed: [] },
    ],
  },
  {
    ...NEXT,
    id: "7",
    status: "failed",
    started_at: "2026-12-01T08:00:00Z",
    ended_at: "2026-12-01T08:30:00Z",
    error: "No signal from q3",
    nodes: [
      { name: "t1", status: "failed", elements: ["q3"], failed: ["q3"] },
      { name: "t2", status: "skipped", elements: [], failed: [] },
    ],
  },
];
const RECIPES = [
  {
    name: "readout",
    label: "Readout",
    nodes: ["resonator_spectroscopy", "readout_frequency"],
    interval: null,
    next_run_at: null,
  },
];
const ANSWERS: Record<string, unknown> = {};

beforeEach(() => {
  Object.assign(ANSWERS, {
    "/health": { version: "2027.1.0" },
    "/devices/aurora": DEVICE,
    "/devices/aurora/recalibrations": { data: RUNS },
    "/devices/aurora/recipes": RECIPES,
    "/calibrations/aurora": {
      last_calibrated: "2026-12-01T08:30:00Z",
      qubits: [],
    },
  });
  fetch.mockReset();
  fetch.mockImplementation(async ({ url, method }) =>
    method === "GET"
      ? new Response(JSON.stringify(ANSWERS[getPath(url)]))
      : new Response(null, { status: 204 }),
  );
});

it("shows what is scheduled, and what has begun", async () => {
  renderPage();

  expect(
    await screen.findByRole("row", { name: /^Full All 24 h In/ }),
  ).toBeVisible();
  expect(
    screen.getByRole("row", {
      name: /^Readout resonator spectroscopy, readout frequency Manual –/,
    }),
  ).toBeVisible();
  expect(
    await screen.findByRole("row", { name: /^Readout.*executing/ }),
  ).toBeVisible();
  expect(
    screen.getByRole("row", {
      name: /^Full.*30 min.*failed.*No signal from q3/,
    }),
  ).toBeVisible();
});

it("shows how each step of the calibration under way goes", async () => {
  renderPage();

  const bar = await screen.findByRole("progressbar");
  expect(bar).toHaveAttribute("aria-valuenow", "1");
  expect(bar).toHaveAttribute("aria-valuemax", "3");
  expect(screen.getByText("Step 2 of 3 · readout frequency")).toBeVisible();
  const steps = screen.getAllByRole("listitem").map((step) => step.textContent);
  expect(steps).toEqual([
    "resonator spectroscopyFailed for q2successful",
    "readout frequencyexecuting",
    "t1scheduled",
  ]);
});

it("shows no progress while no calibration is under way", async () => {
  ANSWERS["/devices/aurora/recalibrations"] = { data: [NEXT, RUNS[2]] };
  renderPage();

  await screen.findByRole("row", { name: /^Full.*30 min/ });
  expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
});

it("shows the steps of a calibration that has ended", async () => {
  renderPage();

  await userEvent.click(
    await screen.findByRole("row", { name: /^Full.*30 min/ }),
  );

  const panel = await screen.findByRole("dialog");
  expect(within(panel).getByText("No signal from q3")).toBeVisible();
  const steps = within(panel).getAllByRole("listitem");
  expect(steps.map((step) => step.textContent)).toEqual([
    "t1Failed for q3failed",
    "t2skipped",
  ]);
});

it("warns of a runner of another minor version", async () => {
  renderPage();

  await userEvent.hover(
    await screen.findByRole("button", { name: "Other version than the cloud" }),
  );

  expect(await screen.findByRole("tooltip")).toHaveTextContent(
    "Install 2027.1",
  );
});

it("disables a chip after saying what becomes of its queue", async () => {
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Disable" }));
  expect(screen.getByRole("dialog")).toHaveTextContent(
    "the 3 jobs in its queue wait",
  );
  await confirm("Disable");

  expect(await findChanges()).toEqual([
    ["PUT /devices/aurora/switch", { is_on: false }],
  ]);
});

it("runs and cancels calibrations", async () => {
  renderPage();
  await screen.findByRole("row", { name: /^Full All 24 h/ });

  await userEvent.click(screen.getByRole("button", { name: "Run Full" }));
  await confirm("Run");
  await userEvent.click(screen.getByRole("button", { name: "Run Readout" }));
  await confirm("Run");
  await userEvent.click(screen.getByRole("button", { name: "Cancel Readout" }));
  await confirm("Cancel calibration");

  expect(await findChanges()).toEqual([
    ["PUT /devices/aurora/recalibration-schedule", { interval: 86_400 }],
    ["POST /devices/aurora/recipes/readout/run", null],
    ["POST /devices/aurora/recalibrations/8/cancel", null],
  ]);
});

it("lists a run that waits for the queue, and takes it back", async () => {
  const run = { ...NEXT, recipe: "readout", interval: null };
  ANSWERS["/devices/aurora/recalibrations"] = {
    data: [{ ...run, due_at: "2026-12-01T10:00:00Z" }],
  };
  renderPage();
  expect(
    await screen.findByRole("row", { name: /^Readout – – pending/ }),
  ).toBeVisible();

  await userEvent.click(screen.getByRole("button", { name: "Cancel Readout" }));
  await confirm("Cancel calibration");

  expect(await findChanges()).toEqual([
    ["POST /devices/aurora/recalibrations/9/cancel", null],
  ]);
});

it("offers nothing that would delete a schedule that it does not know", async () => {
  fetch.mockImplementation(async ({ url }) =>
    url.includes("recalibrations")
      ? new Response(JSON.stringify({ detail: "lost" }), { status: 502 })
      : new Response(JSON.stringify(ANSWERS[getPath(url)])),
  );
  renderPage();

  expect(
    await screen.findByRole("button", { name: "Run Readout" }),
  ).toBeEnabled();
  expect(
    screen.queryByRole("button", { name: "Run Full" }),
  ).not.toBeInTheDocument();
  expect(
    screen.queryByRole("button", { name: "Edit schedule" }),
  ).not.toBeInTheDocument();
});

it("runs a full calibration once if there is no schedule", async () => {
  ANSWERS["/devices/aurora/recalibrations"] = { data: [] };
  renderPage();
  expect(
    await screen.findByRole("row", { name: /^Full All Manual –/ }),
  ).toBeVisible();

  await userEvent.click(screen.getByRole("button", { name: "Run Full" }));
  await confirm("Run");

  expect(await findChanges()).toEqual([
    ["PUT /devices/aurora/recalibration-schedule", { interval: 0 }],
  ]);
});

it("changes the schedule, and stops it", async () => {
  renderPage();
  await screen.findByRole("row", { name: /^Full All 24 h/ });

  await userEvent.click(screen.getByRole("button", { name: "Edit schedule" }));
  await userEvent.clear(screen.getByLabelText("Interval in hours"));
  await userEvent.type(screen.getByLabelText("Interval in hours"), "12");
  await userEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
  );
  await userEvent.click(screen.getByRole("button", { name: "Edit schedule" }));
  await userEvent.click(screen.getByRole("switch", { name: "Enabled" }));
  await userEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
  );

  const changes = await findChanges();
  expect(changes[0]).toEqual([
    "PUT /devices/aurora/recalibration-schedule",
    { starts_at: expect.stringMatching(/^(2999|2998)-/), interval: 43_200 },
  ]);
  expect(changes[1]).toEqual([
    "DELETE /devices/aurora/recalibration-schedule",
    null,
  ]);
});

it("calibrates no chip that is not online", async () => {
  ANSWERS["/devices/aurora"] = {
    ...DEVICE,
    is_online: false,
    is_switched_off: true,
  };
  renderPage();

  expect(
    await screen.findByRole("button", { name: "Run Full" }),
  ).toBeDisabled();
  expect(screen.getByRole("button", { name: "Edit schedule" })).toBeDisabled();
  await userEvent.click(screen.getByRole("button", { name: "Enable" }));

  expect(await findChanges()).toEqual([
    ["PUT /devices/aurora/switch", { is_on: true }],
  ]);
});

async function confirm(button: string) {
  const dialog = await screen.findByRole("dialog");
  await userEvent.click(within(dialog).getByRole("button", { name: button }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
}

/** Finds what the page asked the cloud to change, as "PATCH /users/2" with what it sent. */
async function findChanges() {
  const requests = fetch.mock.calls
    .map(([request]) => request)
    .filter(({ method }) => method !== "GET");
  return Promise.all(
    requests.map(async (request) => [
      `${request.method} ${getPath(request.url)}`,
      JSON.parse((await request.clone().text()) || "null"),
    ]),
  );
}

function getPath(url: string): string {
  return new URL(url).pathname.replace("/api/v1", "");
}

function renderPage() {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter initialEntries={["/admin/chips/aurora"]}>
        <Suspense>
          <Routes>
            <Route path="/admin/chips/:name" element={<AdminChipPage />} />
          </Routes>
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
