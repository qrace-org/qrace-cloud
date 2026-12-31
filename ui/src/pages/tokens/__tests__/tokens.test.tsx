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
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DateTime } from "luxon";
import { Suspense } from "react";
import { createMemoryRouter, RouterProvider } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { tokenRulesQuery } from "@/lib/api/tokens";
import { TokensPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const ANSWERS: Record<string, unknown> = {
  "GET /me": { id: "grace" },
  "GET /projects": {
    data: [
      { id: "1", name: "grace@example.com", is_personal: true, is_active: true },
      { id: "2", name: "Chemistry", is_personal: false, is_active: false },
    ],
  },
  "GET /token-rules": { max_days: 90 },
  "GET /tokens": {
    data: [
      { id: "a", title: "Laptop", project_id: "1", expires_at: "2099-01-01T00:00:00Z" },
      { id: "b", title: "Cluster", project_id: "2", expires_at: "2026-01-01T00:00:00Z" },
      { id: "c", title: "Script", project_id: null, expires_at: "2099-01-01T00:00:00Z" },
    ],
  },
};

const sent: unknown[] = [];

beforeEach(() => {
  sent.length = 0;
  fetch.mockImplementation(async (request) => {
    const { method, url } = request;
    if (method === "POST") sent.push(await request.json());
    const path = new URL(url).pathname.replace("/api/v1", "");
    return new Response(JSON.stringify(ANSWERS[`${method} ${path}`]));
  });
});

it("lists the tokens with their projects, and says which have expired", async () => {
  renderPage();

  const rows = (await screen.findAllByRole("row")).slice(1);
  expect(rows[0]).toHaveTextContent(/Laptop.*Personal.*active/);
  expect(rows[1]).toHaveTextContent(/Cluster.*Chemistry.*expired/);
  expect(rows[2]).toHaveTextContent(/Script.*None.*active/);
});

it("asks for what a token needs before it makes one", async () => {
  renderPage();
  await userEvent.click(await screen.findByRole("button", { name: "New token" }));
  await userEvent.clear(await screen.findByLabelText("Expiry"));

  await userEvent.click(screen.getByRole("button", { name: "Create" }));

  const panel = within(screen.getByRole("dialog"));
  expect(await panel.findAllByText("Required")).toHaveLength(2);
  expect(fetch).not.toHaveBeenCalledWith(expect.objectContaining({ method: "POST" }));
});

it("counts the days until the expiry", async () => {
  const client = new QueryClient();
  client.setQueryData(tokenRulesQuery.queryKey, { max_days: 90 });
  renderPage(client);
  await userEvent.click(await screen.findByRole("button", { name: "New token" }));
  await userEvent.type(await screen.findByLabelText("Name"), "Laptop");
  const expiry = screen.getByLabelText("Expiry");
  fireEvent.change(expiry, { target: { value: DateTime.now().toISODate() } });
  await userEvent.click(screen.getByRole("button", { name: "Create" }));
  expect(await screen.findByText("Must be in the future")).toBeVisible();
  fireEvent.change(expiry, { target: { value: "2999-01-01" } });
  expect(await screen.findByText("Max 90 days ahead")).toBeVisible();

  const day = DateTime.now().plus({ days: 7 }).toISODate();
  fireEvent.change(expiry, { target: { value: day } });
  await userEvent.click(screen.getByRole("button", { name: "Create" }));

  await vi.waitFor(() => expect(sent).toEqual([{ title: "Laptop", project_id: "1", days: 7 }]));
});

it("stays open until the token is made", async () => {
  renderPage();
  await userEvent.click(await screen.findByRole("button", { name: "New token" }));
  await userEvent.type(await screen.findByLabelText("Name"), "Laptop");
  let answer = (_: Response) => {};
  fetch.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
  await userEvent.click(screen.getByRole("button", { name: "Create" }));

  await userEvent.keyboard("{Escape}");
  answer(new Response(JSON.stringify({ project_id: "1", secret: "abc" })));

  expect(await screen.findByText("abc")).toBeVisible();
});

function renderPage(client = new QueryClient()) {
  render(
    <QueryClientProvider client={client}>
      <Suspense>
        <RouterProvider
          router={createMemoryRouter([{ path: "/", element: <TokensPage /> }])}
        />
      </Suspense>
    </QueryClientProvider>,
  );
}
