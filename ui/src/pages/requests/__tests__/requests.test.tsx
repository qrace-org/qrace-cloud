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
import { Suspense } from "react";
import { createMemoryRouter, RouterProvider } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { RequestsPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const ANSWERS: Record<string, unknown> = {
  "/me": { id: "grace" },
  "/projects": {
    data: [
      { id: "1", name: "grace@example.com", is_personal: true, is_active: true },
      { id: "2", name: "Chemistry", is_personal: false, is_active: true },
    ],
  },
  "/requests": { data: [] },
  "/devices": { data: [{ name: "loke" }, { name: "thor", is_calibration_allowed: true }] },
  "/projects/42/name": { id: "42", name: "Physics" },
};
const sent: unknown[] = [];

beforeEach(() => {
  sent.length = 0;
  fetch.mockImplementation(async (request) => {
    if (request.method === "POST") sent.push(await request.json());
    const path = new URL(request.url).pathname.replace("/api/v1", "");
    return new Response(JSON.stringify(ANSWERS[path]));
  });
});

it("asks for storage in MiB", async () => {
  renderAt("/requests?new=storage&project=2");

  const amount = await screen.findByLabelText("Amount in MiB");
  await userEvent.clear(amount);
  await userEvent.type(amount, "3");
  await userEvent.type(screen.getByLabelText("Reason"), "Many circuits");
  await userEvent.click(screen.getByRole("button", { name: "Submit" }));

  const wish = { kind: "storage", project_id: "2", bytes: 3 << 20 };
  await vi.waitFor(() =>
    expect(sent).toEqual([{ reason: "Many circuits", wish }]),
  );
});

it("asks for time for the project in the address", async () => {
  const router = renderAt("/requests?new=time&project=2");
  expect(await screen.findByLabelText("Project")).toHaveTextContent("Chemistry");

  await userEvent.type(screen.getByLabelText("Reason"), "A course");
  await userEvent.click(screen.getByRole("button", { name: "Submit" }));

  await vi.waitFor(() => expect(router.state.location.search).toBe(""));
  const wish = { kind: "time", project_id: "2", qpu_seconds: 3600 };
  expect(sent).toEqual([{ reason: "A course", wish }]);
});

it("chooses no other project for one that cannot be chosen", async () => {
  renderAt("/requests?new=time&project=gone");
  expect(await screen.findByLabelText("Project")).toHaveTextContent("Select…");
  expect(screen.getByText("Project not found")).toBeVisible();
  await userEvent.type(screen.getByLabelText("Reason"), "A course");

  await userEvent.click(screen.getByRole("button", { name: "Submit" }));

  expect(await screen.findByText("Required")).toBeVisible();
  expect(sent).toEqual([]);
});

it("asks for access to the project of an invite, by its name", async () => {
  renderAt("/requests?new=membership&project=42");

  expect(await screen.findByLabelText("Project")).toHaveValue("Physics");
  await userEvent.type(screen.getByLabelText("Reason"), "We share a chip");
  await userEvent.click(screen.getByRole("button", { name: "Submit" }));

  await vi.waitFor(() =>
    expect(sent).toMatchObject([{ wish: { kind: "membership", project_id: "42" } }]),
  );
});

it("asks to calibrate a chip", async () => {
  renderAt("/requests?new=calibration");
  (await screen.findByRole("combobox", { name: "Chip" })).focus();
  await userEvent.keyboard("{Enter}");
  const thor = await screen.findByRole("option", { name: "thor" });
  expect(screen.queryByRole("option", { name: "loke" })).not.toBeInTheDocument();
  await userEvent.click(thor);
  await userEvent.type(screen.getByLabelText("Reason"), "A thesis");

  await userEvent.click(screen.getByRole("button", { name: "Submit" }));

  const wish = { kind: "calibration", device: "thor" };
  await vi.waitFor(() => expect(sent).toEqual([{ reason: "A thesis", wish }]));
});

it("does not offer calibration if no chip allows it", async () => {
  const chips = ANSWERS["/devices"];
  ANSWERS["/devices"] = { data: [{ name: "loke" }] };
  renderAt("/requests?new=time");
  (await screen.findByRole("combobox", { name: "Type" })).focus();

  await userEvent.keyboard("{Enter}");

  expect(await screen.findByRole("option", { name: "Pulse access" })).toBeVisible();
  expect(screen.queryByRole("option", { name: "Calibration access" })).not.toBeInTheDocument();
  ANSWERS["/devices"] = chips;
});

it("sends nothing until it has all that a new project needs", async () => {
  renderAt("/requests?new=new-project");
  await userEvent.clear(await screen.findByLabelText("Amount in minutes"));

  await userEvent.click(screen.getByRole("button", { name: "Submit" }));

  expect(await screen.findAllByText("Required")).toHaveLength(2);
  expect(screen.getByText("Must be more than 0")).toBeVisible();
  expect(sent).toEqual([]);
});

it("asks for a project that is encrypted from its start", async () => {
  renderAt("/requests?new=new-project");

  await userEvent.type(await screen.findByLabelText("Name"), "Optics");
  await userEvent.click(screen.getByRole("switch", { name: "Encryption" }));
  await userEvent.type(screen.getByLabelText("Reason"), "A course");
  await userEvent.click(screen.getByRole("button", { name: "Submit" }));

  const wish = {
    kind: "new-project",
    name: "Optics",
    description: "",
    qpu_seconds: 3600,
    is_encrypted: true,
  };
  await vi.waitFor(() => expect(sent).toEqual([{ reason: "A course", wish }]));
});

it.each([
  ["nothing known", "toString"],
  ["what only a booking asks for", "booking"],
])("opens no form for an address that asks for %s", async (_, kind) => {
  renderAt(`/requests?new=${kind}`);

  expect(await screen.findByText("No requests")).toBeVisible();
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

function renderAt(address: string) {
  const routes = [{ path: "/requests", element: <RequestsPage /> }];
  const router = createMemoryRouter(routes, { initialEntries: [address] });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Suspense>
        <RouterProvider router={router} />
      </Suspense>
    </QueryClientProvider>,
  );
  return router;
}
