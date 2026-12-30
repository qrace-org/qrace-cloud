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
import { MemoryRouter } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { ProjectsPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const PERSONAL = {
  id: "1",
  name: "grace@example.com",
  description: "",
  owner_id: "grace",
  is_personal: true,
  is_active: true,
  is_pulse_allowed: true,
  qpu_seconds: 90,
};
const SHARED = {
  ...PERSONAL,
  id: "2",
  name: "Chemistry",
  owner_id: "hedy",
  is_personal: false,
  is_pulse_allowed: false,
};
const INACTIVE = { ...SHARED, id: "3", name: "Course", is_active: false };
const ANSWERS: Record<string, unknown> = {
  "/me": { id: "grace" },
  "/projects": { data: [SHARED, INACTIVE, PERSONAL] },
  "/projects/2/members": [
    { user_id: "grace", email: "grace@example.com" },
    { user_id: "hedy", email: "hedy@example.com" },
  ],
  "/projects/3/members": [],
};

beforeEach(() => {
  fetch.mockImplementation(async ({ url }) => {
    const path = new URL(url).pathname.replace("/api/v1", "");
    return new Response(JSON.stringify(ANSWERS[path]));
  });
});

it("lists the projects with their time, and what one is in them", async () => {
  renderPage();

  const rows = (await screen.findAllByRole("row")).slice(1);
  expect(rows[0]).toHaveTextContent(/Chemistry.*1.5 min.*Member.*active/);
  expect(rows[1]).toHaveTextContent(/Course.*Member.*inactive/);
  expect(rows[2]).toHaveTextContent(/grace@example.com.*1.5 min.*Owner.*active/);
});

it("offers a member to leave, and nothing that only the owner may do", async () => {
  renderPage();

  await userEvent.click(await screen.findByText("Chemistry"));

  expect(await screen.findByText("hedy@example.com")).toBeVisible();
  expect(screen.getByText(/The owner decides/)).toBeVisible();
  expect(screen.getByRole("button", { name: "Leave project" })).toBeVisible();
  for (const name of ["Add a member", "Make owner", "Remove", "Delete project"]) {
    expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
  }
  expect(screen.getByRole("link", { name: "Ask for your own pulses" })).toHaveAttribute(
    "href",
    "/requests?new=pulses&project=2",
  );
});

it("has no members in one's personal project, which cannot be left", async () => {
  renderPage();

  await userEvent.click(await screen.findByText("grace@example.com"));

  expect(screen.getByRole("link", { name: "Ask for more time" })).toBeVisible();
  expect(screen.queryByText("Members")).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /project$/ })).not.toBeInTheDocument();
  expect(screen.queryByRole("link", { name: "Ask for your own pulses" })).not.toBeInTheDocument();
});

it("offers nothing to ask for a project that is not active", async () => {
  renderPage();

  await userEvent.click(await screen.findByText("Course"));

  expect(await screen.findByRole("button", { name: "Leave project" })).toBeVisible();
  expect(screen.queryByRole("link", { name: /^Ask for/ })).not.toBeInTheDocument();
});

function renderPage() {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter>
        <Suspense>
          <ProjectsPage />
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
