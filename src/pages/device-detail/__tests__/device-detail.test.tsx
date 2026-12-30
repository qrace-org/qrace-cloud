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
import { Settings } from "luxon";
import { Suspense } from "react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DeviceDetailPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const HOUR_MILLISECONDS = 60 * 60 * 1000;
const DEVICE = {
  name: "loke",
  version: "1.0.0",
  number_of_qubits: 3,
  qubit_ids: ["q1", "q2", "q3"],
  is_simulator: false,
  is_online: true,
  is_switched_off: false,
  basis_gates: ["rz", "cz"],
  open_pulse: false,
  coordinates: [[0, 0], [1, 0], [1, 1]],
  coupling_map: [[0, 1], [1, 0], [1, 2]],
};
const CALIBRATION = {
  last_calibrated: new Date().toISOString(),
  qubits: [
    { name: "q1", anharmonicity: { value: -210_000_000, unit: "Hz" } },
    { name: "q2", anharmonicity: { value: -1_900_000_000, unit: "Hz" } },
    { name: "q3", anharmonicity: null },
  ],
};
const ANSWERS = {
  "/me": { id: "grace" },
  "/devices/loke": DEVICE,
  "/calibrations/loke": CALIBRATION,
  "/devices/loke/bookings": { data: [] },
};

beforeEach(() => {
  Settings.defaultLocale = "en-US";
  answer(ANSWERS);
});

it("draws the qubits, with each coupler once", async () => {
  const { container } = renderPage();

  expect(await screen.findByRole("img", { name: "Qubit 2: Not measured" })).toBeInTheDocument();
  expect(screen.getAllByRole("img", { name: /^Qubit/ })).toHaveLength(3);
  expect(container.querySelectorAll("svg line")).toHaveLength(2);
  expect(screen.getByRole("figure")).toHaveTextContent("-1.9 GHz-0.21 GHz");
});

it("shows a value at its own qubit, whatever the order of the calibration", async () => {
  const qubits = [{ name: "q9" }, ...CALIBRATION.qubits].reverse();
  answer({ ...ANSWERS, "/calibrations/loke": { ...CALIBRATION, qubits } });
  renderPage();

  await userEvent.click(await screen.findByRole("tab", { name: "Table" }));

  const rows = screen.getAllByRole("row").slice(1);
  expect(rows.map((row) => row.textContent)).toEqual(["0 q1-0.21", "1 q2-1.9", "2 q3–"]);
});

it("draws the qubits of a chip that was never calibrated", async () => {
  answer({ ...ANSWERS, "/calibrations/loke": 404 });

  renderPage();

  expect(await screen.findByText("This chip has no measured parameters yet")).toBeVisible();
  expect(screen.getAllByRole("img", { name: /^Qubit/ })).toHaveLength(3);
  expect(screen.getByRole("tab", { name: "Table" })).toBeDisabled();
});

it("explains the words that not everyone knows", async () => {
  renderPage();

  await userEvent.click(
    await screen.findByRole("button", { name: "What is this: Your own pulses?" }),
  );

  expect(await screen.findByText(/which microwave pulses it plays/)).toBeVisible();
});

it("has the parameter that is shown as its heading, and as the menu to choose another", async () => {
  const [q1, ...others] = CALIBRATION.qubits;
  const qubits = [{ ...q1, t1_decoherence: { value: 1e-5, unit: "s" } }, ...others];
  answer({ ...ANSWERS, "/calibrations/loke": { ...CALIBRATION, qubits } });
  renderPage();
  expect(await screen.findByRole("heading", { name: "T1" })).toBeVisible();

  screen.getByRole("combobox", { name: "Parameter" }).focus();
  await userEvent.keyboard("{Enter}{ArrowDown}{Enter}");

  expect(screen.getByRole("heading", { name: "Anharmonicity" })).toBeVisible();
  await userEvent.click(screen.getByRole("tab", { name: "Table" }));
  expect(screen.getByRole("heading", { name: "Chip parameters" })).toBeVisible();
  expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
});

it("has a plain heading if there is one parameter", async () => {
  renderPage();

  expect(await screen.findByRole("heading", { name: "Anharmonicity" })).toBeVisible();
  expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("tab", { name: "Table" }));
  expect(screen.getByRole("heading", { name: "Anharmonicity" })).toBeVisible();
});

it("sorts the table by value, and not as text", async () => {
  renderPage();
  await userEvent.click(await screen.findByRole("tab", { name: "Table" }));

  await userEvent.click(screen.getByRole("button", { name: "Anharmonicity (GHz)" }));

  const rows = screen.getAllByRole("row").slice(1);
  expect(rows.map((row) => within(row).getAllByRole("cell")[1].textContent)).toEqual([
    "-1.9",
    "-0.21",
    "–",
  ]);
  expect(screen.getAllByRole("columnheader")[1]).toHaveAttribute("aria-sort", "ascending");
});

it("lists the bookings that are not over, and says which are one's own", async () => {
  const data = [
    makeBooking("over", -3, -2),
    makeBooking("running", -1, 1),
    { ...makeBooking("mine", 2, 3), user_id: "grace" },
  ];
  answer({ ...ANSWERS, "/devices/loke/bookings": { data } });

  renderPage();

  const mine = (await screen.findByText("Yours")).closest("li")!;
  expect(within(mine.closest("ul")!).getAllByRole("listitem")).toHaveLength(2);
});

it("shows the days of a booking above its hours", async () => {
  const night = {
    id: "night",
    starts_at: new Date(2099, 0, 31, 23).toISOString(),
    ends_at: new Date(2099, 1, 1, 1).toISOString(),
  };
  answer({ ...ANSWERS, "/devices/loke/bookings": { data: [night] } });

  renderPage();

  const hours = await screen.findByText("11:00 PM – 1:00 AM");
  expect(hours.previousSibling).toHaveTextContent("Jan 31 – Feb 1, 2099");
});

it.each([
  ["just now", {}],
  ["while the chip is offline", { is_online: false }],
  ["while the chip is switched off", { is_online: false, is_switched_off: true }],
])("says that the bookings cannot be shown %s", async (when, state) => {
  answer({
    ...ANSWERS,
    "/devices/loke": { ...DEVICE, ...state },
    "/devices/loke/bookings": 503,
  });

  renderPage();

  expect(await screen.findByText(`They cannot be shown ${when}.`)).toBeVisible();
});

it("says that bookings may be out of date once the chip is offline", async () => {
  const data = [makeBooking("next", 1, 2)];
  answer({ ...ANSWERS, "/devices/loke/bookings": { data } });
  const { queryClient } = renderPage();
  await screen.findByRole("listitem");

  answer({
    ...ANSWERS,
    "/devices/loke": { ...DEVICE, is_online: false },
    "/devices/loke/bookings": 503,
  });
  queryClient.invalidateQueries();

  expect(await screen.findByText(/^This may have changed since/)).toBeVisible();
  expect(screen.getByRole("listitem")).toBeVisible();
});

/** Makes a booking that starts and ends so many hours from now. */
function makeBooking(id: string, startsIn: number, endsIn: number) {
  const now = Date.now();
  return {
    id,
    starts_at: new Date(now + startsIn * HOUR_MILLISECONDS).toISOString(),
    ends_at: new Date(now + endsIn * HOUR_MILLISECONDS).toISOString(),
  };
}

/** Has the cloud give each answer, or fail with its status if it is a number. */
function answer(answers: Record<string, unknown>) {
  fetch.mockImplementation(async (request) => {
    const path = new URL(request.url).pathname.replace("/api/v1", "");
    const body = answers[path];
    if (typeof body !== "number") return new Response(JSON.stringify(body));
    const detail = `${path} failed`;
    return new Response(JSON.stringify({ detail }), { status: body });
  });
}

function renderPage() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  const page = render(
    <QueryClientProvider client={queryClient}>
      <TooltipProvider>
        <MemoryRouter initialEntries={["/devices/loke"]}>
          <Suspense>
            <Routes>
              <Route path="/devices/:name" element={<DeviceDetailPage />} />
            </Routes>
          </Suspense>
        </MemoryRouter>
      </TooltipProvider>
    </QueryClientProvider>,
  );
  return { ...page, queryClient };
}
