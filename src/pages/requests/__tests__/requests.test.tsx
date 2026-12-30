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

it("asks for time for the project in the address", async () => {
  const router = renderAt("/requests?new=time&project=2");
  expect(await screen.findByLabelText("Project")).toHaveTextContent("Chemistry");

  await userEvent.type(screen.getByLabelText("Why?"), "A course");
  await userEvent.click(screen.getByRole("button", { name: "Send request" }));

  await vi.waitFor(() => expect(router.state.location.search).toBe(""));
  const wish = { kind: "time", project_id: "2", qpu_seconds: 3600 };
  expect(sent).toEqual([{ reason: "A course", wish }]);
});

it("chooses no other project for one that cannot be chosen", async () => {
  renderAt("/requests?new=time&project=gone");
  expect(await screen.findByLabelText("Project")).toHaveTextContent("Choose a project");
  expect(screen.getByText(/this link is for is not active/)).toBeVisible();
  await userEvent.type(screen.getByLabelText("Why?"), "A course");

  await userEvent.click(screen.getByRole("button", { name: "Send request" }));

  expect(await screen.findByText("Choose a project.")).toBeVisible();
  expect(sent).toEqual([]);
});

it("asks for a place in the project of a link", async () => {
  renderAt("/requests?new=membership&project=42");

  expect(await screen.findByLabelText("Id of the project")).toHaveValue("42");
  expect(screen.getByText(/The owner of the project reads this/)).toBeVisible();
});

it("sends nothing until it has all that a new project needs", async () => {
  renderAt("/requests?new=new-project");
  await userEvent.clear(await screen.findByLabelText("Minutes on the chips"));

  await userEvent.click(screen.getByRole("button", { name: "Send request" }));

  expect(await screen.findByText("Give the project a name.")).toBeVisible();
  expect(screen.getByText("Ask for more than none.")).toBeVisible();
  expect(screen.getByText("Say why.")).toBeVisible();
  expect(sent).toEqual([]);
});

it("opens no form for an address that asks for nothing known", async () => {
  renderAt("/requests?new=toString");

  expect(await screen.findByText("You have asked for nothing yet.")).toBeVisible();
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
