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
};
const RUNS = [
  NEXT,
  {
    ...NEXT,
    id: "8",
    recipe: "readout",
    status: "started",
    started_at: "2026-12-01T10:00:00Z",
  },
  {
    ...NEXT,
    id: "7",
    status: "failed",
    started_at: "2026-12-01T08:00:00Z",
    ended_at: "2026-12-01T08:30:00Z",
    error: "No signal from q3",
  },
];
const NODE = {
  element: "qubit",
  depends_on: [],
  stores: [],
  elements: ["q1", "q2"],
  failed: [],
  started_at: null,
  ended_at: null,
};
const NODES = [
  {
    ...NODE,
    name: "resonator_spectroscopy",
    status: "finished",
    failed: ["q2"],
    stores: ["clock_freqs:readout"],
    started_at: "2026-12-01T10:00:00Z",
    ended_at: "2026-12-01T10:00:43Z",
  },
  { ...NODE, name: "rabi_oscillations", status: "started", depends_on: [0] },
  { ...NODE, name: "t1", status: "scheduled", depends_on: [1], elements: [] },
];
const RESULTS = [
  {
    element: "q1",
    error: null,
    values: [
      {
        name: "frequency",
        value: 6.5e9,
        error: 1000,
        unit: "Hz",
        stored_as: "clock_freqs:readout",
      },
    ],
    sweep: {
      name: "ro_frequencies",
      unit: "Hz",
      points: [6.4e9, 6.5e9, 6.6e9],
      lines: [{ at: [], measured: [1, 0.5, 1], fitted: [1, 0.4, 1] }],
    },
  },
  { element: "q2", error: "no dip", values: [], sweep: null },
  {
    element: "q3",
    error: null,
    values: [],
    sweep: {
      name: "number_of_cliffords",
      unit: "",
      points: [0, 8],
      lines: [0, 1].map((state) => ({
        at: [{ name: "state", value: state, unit: "" }],
        measured: [1 - state, 0.5],
        fitted: null,
      })),
      qubit: "q3",
    },
    shots: {
      states: [
        { state: 0, points: [[1, 1]] },
        { state: 1, points: [[-1, 1]] },
      ],
      boundaries: [
        [
          [0, 3],
          [0, -3],
        ],
      ],
    },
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
    "/devices/aurora/recalibrations/8/nodes": NODES,
    "/devices/aurora/recalibrations/8/nodes/0/results": RESULTS,
    "/devices/aurora/recalibrations/7/nodes": [],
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
      name: /^Readout Resonator spectroscopy, Readout frequency Manual –/,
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

it("follows the calibration under way step by step", async () => {
  renderPage();

  const bar = await screen.findByRole("progressbar");
  expect(bar).toHaveAttribute("aria-valuenow", "1");
  expect(bar).toHaveAttribute("aria-valuemax", "3");
  expect(bar.parentElement).toHaveTextContent(
    "Step 2 of 3 · Rabi oscillations",
  );
  const card = screen.getByRole("region", { name: "Step" });
  expect(card).toHaveTextContent("Rabi oscillationsexecuting2 qubits");
  expect(getGraphNode("Resonator spectroscopy")).toHaveTextContent(
    "partly failed",
  );
  expect(getGraphNode("T1")).toHaveTextContent("scheduled");
});

it("shows what a step found of each qubit", async () => {
  renderPage();
  await screen.findByRole("progressbar");

  await userEvent.click(getGraphNode("Resonator spectroscopy"));

  const card = screen.getByRole("region", { name: "Step" });
  expect(card).toHaveTextContent("partly failed1 of 2 qubits · 43 s");
  // the one that failed comes first
  expect(await within(card).findByText("no dip")).toBeVisible();
  await userEvent.click(within(card).getByRole("button", { name: "q1" }));
  expect(
    within(card).getByRole("img", { name: "Resonator spectroscopy of q1" }),
  ).toBeVisible();
  expect(card).toHaveTextContent("Frequency6.5000000 GHz ± 1 kHz");
  expect(card).toHaveTextContent("Setsclock_freqs:readout");
  await userEvent.click(
    within(card).getByRole("button", { name: "Rabi oscillations" }),
  );
  expect(card).toHaveTextContent("executing2 qubits");
});

it("draws the single shots of a step, and the share of them in each state", async () => {
  renderPage();
  await screen.findByRole("progressbar");
  await userEvent.click(getGraphNode("Resonator spectroscopy"));
  const card = screen.getByRole("region", { name: "Step" });

  await userEvent.click(await within(card).findByRole("button", { name: "q3" }));

  expect(
    within(card).getByRole("img", { name: "Single shots of q3" }),
  ).toBeVisible();
  expect(card).toHaveTextContent("Share of shots · q3");
  // in the legend of each chart
  expect(within(card).getAllByText("State 1")).toHaveLength(2);
  expect(within(card).getByText("Boundary")).toBeVisible();
});

it("does not say of a step that was stopped how many qubits it calibrated", async () => {
  ANSWERS["/devices/aurora/recalibrations"] = { data: [NEXT, RUNS[2]] };
  ANSWERS["/devices/aurora/recalibrations/7/nodes"] = [
    { ...NODE, name: "t1", status: "cancelled" },
  ];
  renderPage();

  const card = await screen.findByRole("region", { name: "Step" });
  expect(card).toHaveTextContent("T1cancelled2 qubits");
  expect(getGraphNode("T1")).not.toHaveTextContent("2/2");
});

it("reads the points of a chart with the keyboard", async () => {
  renderPage();
  await screen.findByRole("progressbar");
  await userEvent.click(getGraphNode("Resonator spectroscopy"));
  const card = screen.getByRole("region", { name: "Step" });
  await userEvent.click(await within(card).findByRole("button", { name: "q1" }));

  screen.getByRole("img", { name: "Resonator spectroscopy of q1" }).focus();
  await userEvent.keyboard("{ArrowRight}{ArrowRight}");

  expect(within(card).getByRole("status")).toHaveTextContent("6.5 GHz0.5");
});

it("keeps the last calibration in sight, and leads to each one", async () => {
  ANSWERS["/devices/aurora/recalibrations"] = { data: [NEXT, RUNS[2]] };
  renderPage();

  expect(await screen.findByText("No steps")).toBeVisible();
  expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
  expect(screen.getByRole("link", { name: "Full" })).toHaveAttribute(
    "href",
    "/admin/chips/aurora/calibrations/7",
  );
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
  // it is beside the graph, and in the history too
  const [cancel] = screen.getAllByRole("button", { name: "Cancel Readout" });
  await userEvent.click(cancel);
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

/** The button of a step in the graph. */
function getGraphNode(name: string): HTMLElement {
  const list = screen.getAllByRole("list")[0];
  return within(list).getByRole("button", { name: new RegExp(`^${name}`) });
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
