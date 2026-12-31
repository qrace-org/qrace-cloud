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
import { MemoryRouter, useLocation } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { Announcement } from "../announcement";
import { NoticesBell } from "../topbar/notices-bell";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const REQUEST = {
  id: "request",
  kind: "request",
  severity: "info",
  title: "Project access request for Chemistry",
  body: "We share a chip.",
  is_for_everyone: false,
  is_read: false,
  starts_at: "2027-01-01T00:00:00Z",
};
const PAUSE = {
  ...REQUEST,
  id: "pause",
  kind: "announcement",
  title: "No chips on Friday",
  is_for_everyone: true,
};
const FAULT = { ...PAUSE, id: "fault", severity: "critical", title: "The fridge is warm" };

let notices: { id: string; is_read: boolean }[];

beforeEach(() => {
  fetch.mockImplementation(async ({ method, url }) => {
    if (method === "GET") return new Response(JSON.stringify({ data: notices }));
    const [, id] = /notices\/(\w+)\/read$/.exec(url) ?? [];
    notices = notices.map((notice) =>
      !id || notice.id === id ? { ...notice, is_read: true } : notice,
    );
    return new Response(null, { status: 204 });
  });
});

it("counts what one has not read, and leads to what it is about", async () => {
  notices = [REQUEST, { ...REQUEST, id: "old", title: "Old", is_read: true }];
  renderAll();

  const bell = await screen.findByRole("button", { name: "Notifications, 1 unread" });
  await userEvent.click(bell);
  await userEvent.click(screen.getByRole("link", { name: /^Project access request/ }));

  expect(screen.getByText("/approvals")).toBeVisible();
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(await screen.findByRole("button", { name: "Notifications" })).toBeVisible();
});

it("marks all as read, and keeps them in the panel", async () => {
  notices = [REQUEST, PAUSE];
  renderAll();
  await userEvent.click(await screen.findByRole("button", { name: /2 unread/ }));

  await userEvent.click(screen.getByRole("button", { name: "Mark all as read" }));

  const panel = within(screen.getByRole("dialog"));
  await vi.waitFor(() => expect(panel.queryByText("Unread")).not.toBeInTheDocument());
  expect(panel.getAllByRole("listitem")).toHaveLength(2);
});

it("shows the gravest announcement above the page, and the next once that is closed", async () => {
  notices = [PAUSE, REQUEST, FAULT];
  renderAll();
  const status = screen.getByRole("status");
  expect(status).toBeEmptyDOMElement();
  const line = await screen.findByRole("region", { name: "Announcement" });
  expect(status).toHaveTextContent("The fridge is warm");
  expect(line).toHaveTextContent("The fridge is warm");

  const close = { name: "Close announcement" };
  await userEvent.click(within(line).getByRole("button", close));
  await vi.waitFor(() => expect(line).toHaveTextContent("No chips on Friday"));
  await userEvent.click(within(line).getByRole("button", close));

  await vi.waitFor(() =>
    expect(screen.queryByRole("region", { name: "Announcement" })).not.toBeInTheDocument(),
  );
});

function renderAll() {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter>
        <NoticesBell />
        <Announcement />
        <Address />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

function Address() {
  return <p>{useLocation().pathname}</p>;
}
