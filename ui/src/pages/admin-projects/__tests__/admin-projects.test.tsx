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
import { AdminProjectsPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const PROJECT = {
  id: "7",
  name: "Chemistry",
  description: "Molecules",
  owner_id: "2",
  is_personal: false,
  is_active: true,
  is_pulse_allowed: false,
  qpu_seconds: 5400,
  extra_file_bytes: 0,
  member_count: 4,
  created_at: "2026-01-01T00:00:00Z",
};
const PERSONAL = {
  ...PROJECT,
  id: "8",
  name: "hedy@example.com",
  is_personal: true,
  is_active: false,
};
const ORPHAN = { ...PROJECT, id: "9", name: "Optics", owner_id: "3" };
const MEMBERS = [
  { user_id: "2", email: "hedy@example.com" },
  { user_id: "3", email: "lise@example.com" },
  { user_id: "4", email: "rosa@example.com" },
];
const ANSWERS: Record<string, unknown> = {
  "/me": { id: "1", email: "grace@example.com", is_admin: true },
  "/users": {
    data: [
      { id: "1", email: "grace@example.com", is_active: true },
      { id: "2", email: "hedy@example.com", is_active: true },
      { id: "3", email: "lise@example.com", is_active: false },
      { id: "4", email: "rosa@example.com", is_active: false },
    ],
  },
  "/projects": { data: [PROJECT, PERSONAL, ORPHAN] },
  "/projects/7/members": MEMBERS,
  "/projects/9/members": MEMBERS,
};

beforeEach(() => {
  fetch.mockReset();
  fetch.mockImplementation(async ({ url, method }) =>
    method === "GET"
      ? new Response(JSON.stringify(ANSWERS[getPath(url)]))
      : new Response(null, { status: 204 }),
  );
});

it("lists the projects of everyone with their owners", async () => {
  renderPage();

  expect(
    await screen.findByRole("row", {
      name: /Chemistry hedy@example.com 4 1.5 h Disabled active/,
    }),
  ).toBeVisible();
  expect(fetch.mock.calls.map(([{ url }]) => url)).toContainEqual(
    expect.stringContaining("/projects?skip=0&limit=200&all=true"),
  );
});

it("makes a project for an owner whose email it completes", async () => {
  renderPage();
  await userEvent.click(
    await screen.findByRole("button", { name: "New project" }),
  );

  await userEvent.click(screen.getByRole("button", { name: "Create" }));
  expect(screen.getAllByText("Required")).toHaveLength(2);
  await userEvent.type(screen.getByLabelText("Name"), "Optics");
  await userEvent.type(screen.getByLabelText("Owner"), "hed");
  await userEvent.click(
    await screen.findByRole("option", { name: "hedy@example.com" }),
  );
  await userEvent.clear(screen.getByLabelText("Time in minutes"));
  await userEvent.type(screen.getByLabelText("Time in minutes"), "90");
  await userEvent.click(screen.getByRole("button", { name: "Create" }));

  await waitFor(async () =>
    expect(await findChanges()).toEqual([
      [
        "POST /projects",
        {
          name: "Optics",
          description: "",
          owner_email: "hedy@example.com",
          qpu_seconds: 5400,
          is_encrypted: false,
        },
      ],
    ]),
  );
});

it("makes a project encrypted only for oneself", async () => {
  renderPage();
  await userEvent.click(
    await screen.findByRole("button", { name: "New project" }),
  );
  await userEvent.type(screen.getByLabelText("Name"), "Optics");
  const owner = screen.getByLabelText("Owner");

  await userEvent.type(owner, "hedy@example.com");
  expect(screen.queryByLabelText("Encryption")).not.toBeInTheDocument();
  await userEvent.clear(owner);
  await userEvent.type(owner, "grace@example.com");
  await userEvent.click(screen.getByLabelText("Encryption"));
  await userEvent.click(screen.getByRole("button", { name: "Create" }));

  await waitFor(async () =>
    expect(await findChanges()).toMatchObject([
      [
        "POST /projects",
        { owner_email: "grace@example.com", is_encrypted: true },
      ],
    ]),
  );
});

it("changes the time, the pulses and the state of a project", async () => {
  renderPage();
  await userEvent.click(await screen.findByText("Chemistry"));

  await userEvent.click(screen.getByRole("button", { name: "Add time" }));
  await userEvent.clear(screen.getByLabelText("Amount in minutes"));
  await userEvent.type(
    screen.getByLabelText("Amount in minutes"),
    "-30{Enter}",
  );
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Add time" })).toHaveFocus(),
  );
  await userEvent.click(
    screen.getByRole("button", { name: "Add extra storage" }),
  );
  await userEvent.type(screen.getByLabelText("Amount in MiB"), "{Enter}");
  await userEvent.click(screen.getByRole("switch", { name: "Pulses" }));
  await userEvent.click(await screen.findByRole("button", { name: "Disable" }));
  const dialog = await screen.findByRole("dialog", { name: /^Disable/ });
  await userEvent.click(
    within(dialog).getByRole("button", { name: "Disable" }),
  );

  await waitFor(async () =>
    expect(await findChanges()).toEqual([
      ["PATCH /projects/7", { added_qpu_seconds: -1800 }],
      ["PATCH /projects/7", { added_file_bytes: 20 << 20 }],
      ["PATCH /projects/7", { is_pulse_allowed: true }],
      ["PATCH /projects/7", { is_active: false }],
    ]),
  );
});

it("leaves the name, the members and the owner of a project to its owner", async () => {
  renderPage();
  await userEvent.click(await screen.findByText("Chemistry"));

  const panel = within(screen.getByRole("dialog"));
  expect(await panel.findByText("lise@example.com")).toBeVisible();
  for (const name of ["Edit", "Add member", "More for lise@example.com"]) {
    expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
  }
});

it("transfers a project whose owner is disabled to another member", async () => {
  renderPage();
  const row = await screen.findByRole("row", { name: /Optics/ });
  expect(row).toHaveTextContent("lise@example.comdisabled");
  await userEvent.click(row);

  await userEvent.click(
    await screen.findByRole("button", { name: "More for hedy@example.com" }),
  );
  expect(
    screen.queryByLabelText("More for rosa@example.com"),
  ).not.toBeInTheDocument();
  expect(
    screen.queryByRole("menuitem", { name: "Remove" }),
  ).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("menuitem", { name: "Transfer" }));
  await userEvent.click(screen.getByRole("button", { name: "Transfer" }));

  await waitFor(async () =>
    expect(await findChanges()).toEqual([
      ["PATCH /projects/9", { owner_id: "2" }],
    ]),
  );
});

it("does not delete a personal project", async () => {
  renderPage();

  const [name] = await screen.findAllByRole("button", {
    name: "hedy@example.com",
  });
  await userEvent.click(name);

  expect(await screen.findByRole("button", { name: "Enable" })).toBeVisible();
  expect(within(screen.getByRole("dialog")).queryByText("Members")).not.toBeInTheDocument();
  expect(
    screen.queryByRole("button", { name: "Delete project" }),
  ).not.toBeInTheDocument();
});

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
      <MemoryRouter>
        <Suspense>
          <AdminProjectsPage />
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
