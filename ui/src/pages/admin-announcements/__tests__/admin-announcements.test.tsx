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
import { AdminAnnouncementsPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const NOTICE = {
  id: "1",
  kind: "announcement",
  title: "Maintenance",
  body: "The chips are off.",
  severity: "warning",
  user_id: null,
  starts_at: "2020-01-01T00:00:00Z",
  ends_at: null,
};
const ANSWERS: Record<string, unknown> = {
  "/me": { id: "1", is_admin: true },
  "/users": { data: [{ id: "2", email: "hedy@example.com" }] },
  "/notices": {
    data: [
      {
        ...NOTICE,
        id: "2",
        title: "Workshop",
        starts_at: "2999-01-01T00:00:00Z",
      },
      { ...NOTICE, id: "3", title: "Your chip", user_id: "2" },
      { ...NOTICE, id: "4", title: "Failure", ends_at: "2020-01-02T00:00:00Z" },
    ],
  },
};

beforeEach(() => {
  fetch.mockReset();
  fetch.mockImplementation(async ({ url, method }) =>
    method === "GET"
      ? new Response(JSON.stringify(ANSWERS[getPath(url)]))
      : new Response(null, { status: 204 }),
  );
});

it("lists what is announced to anyone at any time", async () => {
  renderPage();

  const rows = (await screen.findAllByRole("row")).slice(1);
  expect(rows[0]).toHaveTextContent(/Workshop.*Warning.*Everyone.*scheduled/);
  await waitFor(() =>
    expect(rows[1]).toHaveTextContent(/Your chip.*hedy@example.com.*active/),
  );
  expect(rows[2]).toHaveTextContent(/Failure.*Everyone.*expired/);
});

it("announces something to everyone, for an hour if nothing else is said", async () => {
  renderPage();
  await userEvent.click(
    await screen.findByRole("button", { name: "New announcement" }),
  );

  await userEvent.type(screen.getByLabelText("Title"), "Workshop");
  await userEvent.type(screen.getByLabelText("Message"), "Come");
  await userEvent.click(screen.getByRole("button", { name: "Publish" }));

  await waitFor(async () => expect(await findChanges()).toHaveLength(1));
  const [[call, sent]] = await findChanges();
  expect(call).toBe("POST /notices");
  expect(sent).toMatchObject({
    title: "Workshop",
    body: "Come",
    severity: "info",
    emails: [],
  });
  expect(Date.parse(sent.ends_at) - Date.parse(sent.starts_at)).toBe(3_600_000);
});

it("announces something to some, and needs the email of each", async () => {
  renderPage();
  await userEvent.click(
    await screen.findByRole("button", { name: "New announcement" }),
  );
  await userEvent.type(screen.getByLabelText("Title"), "Chip");
  await userEvent.type(screen.getByLabelText("Message"), "Back");
  await userEvent.click(screen.getByRole("combobox", { name: "Audience" }));
  await userEvent.click(screen.getByRole("option", { name: "Selected users" }));

  await userEvent.click(screen.getByRole("button", { name: "Publish" }));
  expect(await screen.findByText("Required")).toBeVisible();
  await userEvent.type(screen.getByLabelText("Email"), "hedy@example.com");
  await userEvent.click(screen.getByRole("button", { name: "Add email" }));
  await userEvent.type(screen.getByLabelText("Email 2"), "ada@example.com");
  await userEvent.click(screen.getByRole("button", { name: "Publish" }));

  await waitFor(async () => expect(await findChanges()).toHaveLength(1));
  const [[, sent]] = await findChanges();
  expect(sent.emails).toEqual(["hedy@example.com", "ada@example.com"]);
});

it("does not end an announcement before it starts", async () => {
  renderPage();
  await userEvent.click(
    await screen.findByRole("button", { name: "New announcement" }),
  );
  await userEvent.type(screen.getByLabelText("Title"), "Workshop");
  await userEvent.type(screen.getByLabelText("Message"), "Come");
  await userEvent.clear(screen.getByLabelText("End"));
  await userEvent.type(screen.getByLabelText("End"), "2020-01-01T10:00");

  await userEvent.click(screen.getByRole("button", { name: "Publish" }));

  expect(await screen.findByText("Must be after the start")).toBeVisible();
  expect(await findChanges()).toEqual([]);
});

it("deletes an announcement after a question", async () => {
  renderPage();
  await userEvent.click(await screen.findByText("Workshop"));

  await userEvent.click(screen.getByRole("button", { name: "Delete" }));
  const dialog = await screen.findByRole("dialog", { name: /^Delete/ });
  await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));

  await waitFor(async () =>
    expect(await findChanges()).toEqual([["DELETE /notices/2", null]]),
  );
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
          <AdminAnnouncementsPage />
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
