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


import { QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { Suspense } from "react";
import { createMemoryRouter, RouterProvider } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { useAppStore } from "../lib/app-state";
import { queryClient } from "../lib/query-client";
import { routes } from "../router";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const PERSONAL = {
  id: "1",
  name: "grace@example.com",
  is_personal: true,
  is_active: true,
  qpu_seconds: 90,
};
const SHARED = {
  id: "2",
  name: "Chemistry",
  is_personal: false,
  is_active: true,
  qpu_seconds: 0,
};
/** What the cloud answers to somebody who is signed in, by the address after `/api/v1`. */
const ANSWERS = {
  "/health": { status: "ok", version: "2027.1.0" },
  "/me": { id: "grace", email: "grace@example.com" },
  "/projects": { data: [SHARED, PERSONAL] },
  "/auth/providers": [
    { name: "chalmers", title: "Chalmers" },
    { name: "github", title: "GitHub" },
  ],
};

beforeEach(() => {
  queryClient.clear();
  useAppStore.setState(useAppStore.getInitialState());
  vi.stubGlobal("EventSource", class { close() {} });
  // React prints what an error page shows
  vi.spyOn(console, "error").mockImplementation(() => {});
});

it("shows the bars around a page", async () => {
  answer(ANSWERS);

  renderAt("/");

  expect(await screen.findByRole("link", { name: "Dashboard", current: "page" })).toBeVisible();
  expect(screen.getAllByText("Version 2027.1.0")).not.toHaveLength(0);
  expect(screen.getByRole("combobox", { name: "Project" })).toHaveTextContent("Personal");
  expect(screen.getByText("1.5 min")).toBeVisible();
});

it("works in the project that was chosen", async () => {
  answer(ANSWERS);
  useAppStore.getState().chooseProject("grace", SHARED.id);

  renderAt("/");

  expect(await screen.findByRole("combobox", { name: "Project" })).toHaveTextContent(SHARED.name);
  expect(screen.getByText("0 h")).toBeVisible();
});

it("works in one's own project if the chosen one is gone", async () => {
  answer(ANSWERS);
  useAppStore.getState().chooseProject("grace", "deleted");

  renderAt("/");

  expect(await screen.findByRole("combobox", { name: "Project" })).toHaveTextContent("Personal");
});

it("does not work in the project that somebody else chose in this browser", async () => {
  answer(ANSWERS);
  useAppStore.getState().chooseProject("hedy", SHARED.id);

  renderAt("/");

  expect(await screen.findByRole("combobox", { name: "Project" })).toHaveTextContent("Personal");
});

it("sends whoever is not signed in to all the ways to sign in, and back", async () => {
  answer({ ...ANSWERS, "/me": 401, "/projects": 401 });

  const router = renderAt("/chips/sim_2q?tab=qubits");

  const link = await screen.findByRole("link", { name: "Continue with GitHub" });
  expect(link).toHaveAttribute(
    "href",
    "/api/v1/auth/github/login?return_to=%2Fchips%2Fsim_2q%3Ftab%3Dqubits",
  );
  expect(screen.getByRole("link", { name: "Continue with Chalmers" })).toBeVisible();
  expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Sign in");
  expect(router.state.location.pathname).toBe("/login");
});

it("asks for access to a project where its invite leads", async () => {
  const name = { id: "42", name: "Chemistry" };
  answer({ ...ANSWERS, "/requests": { data: [] }, "/projects/42/name": name });

  const router = renderAt("/join/42");

  const dialog = await screen.findByRole("dialog");
  expect(await within(dialog).findByLabelText("Project")).toHaveValue("Chemistry");
  expect(router.state.location.pathname).toBe("/requests");
});

it("sends to the sign-in when the session ends while a page is open", async () => {
  answer(ANSWERS);
  const router = renderAt("/");
  await screen.findByRole("combobox", { name: "Project" });

  answer({ ...ANSWERS, "/me": 401, "/projects": 401 });
  queryClient.invalidateQueries();

  await waitFor(() => expect(router.state.location.pathname).toBe("/login"));
});

it("says if there is no way to sign in", async () => {
  answer({ ...ANSWERS, "/auth/providers": [] });

  renderAt("/login");

  expect(await screen.findByText("No sign-in methods configured")).toBeVisible();
});

it("says that a page is not found, inside the bars", async () => {
  answer(ANSWERS);

  renderAt("/nowhere");

  expect(await screen.findByText("Not found")).toBeVisible();
  expect(screen.getByRole("combobox", { name: "Project" })).toBeVisible();
});

it("says the same of a chip that is not there", async () => {
  answer({ ...ANSWERS, "/devices/nope": 404, "/calibrations/nope": 404 });

  renderAt("/chips/nope");

  expect(await screen.findByText("Not found")).toBeVisible();
});

it("says so too when a chip is deleted while its page is open", async () => {
  const chip = {
    name: "loke",
    number_of_qubits: 1,
    basis_gates: [],
    coordinates: [],
    coupling_map: [],
  };
  answer({
    ...ANSWERS,
    "/devices/loke": chip,
    "/calibrations/loke": 404,
    "/devices/loke/bookings": { data: [] },
  });
  renderAt("/chips/loke");
  await screen.findByRole("heading", { name: "loke" });

  answer({ ...ANSWERS, "/devices/loke": 404, "/calibrations/loke": 404 });
  queryClient.invalidateQueries();

  expect(await screen.findByText("Not found")).toBeVisible();
});

it("leads administrators to their pages, and nobody else", async () => {
  const users = { data: [{ id: "grace", email: "grace@example.com" }] };
  answer({
    ...ANSWERS,
    "/me": { id: "grace", is_admin: true },
    "/users": users,
    "/requests": { data: [] },
  });
  renderAt("/admin/users");
  expect(await screen.findByRole("heading", { name: "Users" })).toBeVisible();
  expect(screen.getByRole("heading", { name: "Administration" })).toBeVisible();
  cleanup();
  queryClient.clear();

  answer(ANSWERS);
  renderAt("/admin/users");

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "only administrators can view this page",
  );
  expect(screen.queryByRole("heading", { name: "Administration" })).not.toBeInTheDocument();
});

it("says why an answer failed", async () => {
  answer({ ...ANSWERS, "/projects": 500 });
  renderAt("/");
  expect(await screen.findByRole("alert")).toHaveTextContent("/projects failed");
});

it("lets one sign out from an error, and says if that fails too", async () => {
  answer({ ...ANSWERS, "/projects": 500, "/auth/logout": 503 });
  renderAt("/");

  (await screen.findByRole("button", { name: "Sign out" })).click();

  expect(await screen.findByText("Sign-out failed: /auth/logout failed")).toBeVisible();
});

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

function renderAt(address: string) {
  const router = createMemoryRouter(routes, { initialEntries: [address] });
  render(
    <QueryClientProvider client={queryClient}>
      <Suspense>
        <RouterProvider router={router} />
      </Suspense>
    </QueryClientProvider>,
  );
  return router;
}
