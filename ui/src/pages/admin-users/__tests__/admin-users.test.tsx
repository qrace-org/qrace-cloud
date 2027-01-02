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
import { MemoryRouter } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { meQuery } from "@/lib/api/auth";
import { AdminUsersPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const GRACE = {
  id: "1",
  email: "grace@example.com",
  is_admin: true,
  is_active: true,
  created_at: "2026-01-01T00:00:00Z",
  last_active_at: "2026-12-01T00:00:00Z",
  may_calibrate: [] as string[],
};
const HEDY = { ...GRACE, id: "2", email: "hedy@example.com", is_admin: false };
const OTTO = {
  ...HEDY,
  id: "3",
  email: "otto@example.com",
  is_active: false,
  may_calibrate: ["loke"],
};
const ANSWERS: Record<string, unknown> = {
  "/me": GRACE,
  "/users": { data: [GRACE, HEDY, OTTO] },
  "/users/1/lost-projects": [],
  "/users/2/lost-projects": [],
  "/users/3/lost-projects": [{ id: "7", name: "Qubits", has_others: true }],
  "/devices": { data: [{ name: "loke" }, { name: "loke-twin", is_calibration_allowed: true }, { name: "thor" }] },
};

beforeEach(() => {
  fetch.mockReset();
  fetch.mockImplementation(async ({ url, method }) =>
    method === "GET"
      ? new Response(JSON.stringify(ANSWERS[getPath(url)]))
      : new Response(null, { status: 204 }),
  );
});

it("lists the users with their role and whether they may do anything", async () => {
  renderPage();

  const rows = (await screen.findAllByRole("row")).slice(1);
  expect(rows[0]).toHaveTextContent(/grace.*Administrator.*active/);
  expect(rows[1]).toHaveTextContent(/hedy.*User.*active/);
  expect(rows[2]).toHaveTextContent(/otto.*User.*disabled/);
});

it("disables and deletes a user after a question", async () => {
  renderPage();
  await userEvent.click(await screen.findByText("hedy@example.com"));

  await userEvent.click(await screen.findByRole("button", { name: "Disable" }));
  await confirm("Disable user “hedy@example.com”?", "Disable");
  await userEvent.click(screen.getByRole("button", { name: "Delete" }));
  await confirm("Delete user “hedy@example.com”?", "Delete");

  expect(await findChanges()).toEqual([
    ["PATCH /users/2", { is_active: false }],
    ["DELETE /users/2", null],
  ]);
});

it("enables a user again at once", async () => {
  renderPage();
  await userEvent.click(await screen.findByText("otto@example.com"));

  await userEvent.click(screen.getByRole("button", { name: "Enable" }));

  expect(await findChanges()).toEqual([
    ["PATCH /users/3", { is_active: true }],
  ]);
});

it("names the projects that nobody can open without a user", async () => {
  renderPage();
  await userEvent.click(await screen.findByText("otto@example.com"));

  const button = await screen.findByRole("button", { name: "Delete" });
  await waitFor(() => expect(button).toBeEnabled());
  await userEvent.click(button);

  expect(screen.getByText(/Nobody else can open “Qubits”/)).toBeVisible();
});

it("makes a user an administrator after a question", async () => {
  renderPage();
  await userEvent.click(await screen.findByText("hedy@example.com"));

  await userEvent.click(screen.getByRole("combobox", { name: "Role" }));
  await userEvent.click(screen.getByRole("option", { name: "Administrator" }));
  expect(await findChanges()).toEqual([]);
  await confirm("Make “hedy@example.com” an administrator?", "Change");

  expect(await findChanges()).toEqual([["PATCH /users/2", { is_admin: true }]]);
});

it("lets a user calibrate one chip, and takes it back after a question", async () => {
  renderPage();
  await userEvent.click(await screen.findByText("otto@example.com"));
  const real = await screen.findByRole("switch", { name: "Calibration access to loke" });
  const twin = screen.getByRole("switch", { name: "Calibration access to loke-twin" });
  expect(real).toBeChecked();
  expect(twin).not.toBeChecked();
  expect(screen.queryByRole("switch", { name: "Calibration access to thor" })).not.toBeInTheDocument();

  await userEvent.click(twin);
  expect(await findChanges()).toEqual([["PUT /users/3/calibration/loke-twin", null]]);
  await userEvent.click(real);
  await confirm("Remove calibration access to “loke”?", "Remove");

  expect((await findChanges())[1]).toEqual(["DELETE /users/3/calibration/loke", null]);
});

it("does not offer administrators to shut themselves out", async () => {
  renderPage();

  await userEvent.click(await screen.findByText("grace@example.com"));

  expect(await screen.findByText("Joined", { selector: "dt" })).toBeVisible();
  expect(
    screen.queryByRole("button", { name: "Disable" }),
  ).not.toBeInTheDocument();
  expect(
    screen.queryByRole("button", { name: "Delete" }),
  ).not.toBeInTheDocument();
});

async function confirm(title: string, button: string) {
  const dialog = await screen.findByRole("dialog", { name: title });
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
  const client = new QueryClient();
  // the menu around the page has asked for it
  client.setQueryData<object>(meQuery.queryKey, GRACE);
  render(
    <QueryClientProvider client={client}>
      <MemoryRouter>
        <Suspense>
          <AdminUsersPage />
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
