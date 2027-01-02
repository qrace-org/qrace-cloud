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
import { Suspense } from "react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { useNavLinks } from "@/components/layouts/dashboard/components/nav-items";
import { ApprovalsPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const TIME = {
  id: "1",
  email: "grace@example.com",
  wish: { kind: "time", project_id: "9", qpu_seconds: 3600 },
  project_name: "Chemistry",
  reason: "A course",
  status: "pending",
  created_at: "2027-01-02T00:00:00Z",
};
const PULSES = {
  ...TIME,
  id: "2",
  email: "hedy@example.com",
  wish: { kind: "pulses", project_id: "9" },
  created_at: "2027-01-01T00:00:00Z",
};
const BOOKING = {
  ...TIME,
  wish: {
    kind: "booking",
    device: "loke",
    booking_id: "7",
    starts_at: "2027-01-04T10:00:00",
    ends_at: "2027-01-04T12:00:00",
  },
  project_name: "",
};
const WITHDRAWN = { ...TIME, id: "3", status: "withdrawn" };
const DECLINED = {
  ...PULSES,
  id: "4",
  status: "declined",
  decided_by: "root@example.com",
};
const OWN = { id: "9", owner_id: "me", is_personal: false };

let me: object;
let projects: object[];
let requests: object[];
let sent: unknown[];

beforeEach(() => {
  me = { id: "me", is_admin: false };
  projects = [];
  requests = [TIME, PULSES];
  sent = [];
  fetch.mockImplementation(async (request) => {
    const { pathname, searchParams } = new URL(request.url);
    if (request.method === "POST") sent.push(await request.json());
    const isPending = searchParams.get("status") === "pending";
    const answers: Record<string, unknown> = {
      "/api/v1/me": me,
      "/api/v1/projects": { data: projects },
      "/api/v1/requests": {
        data: isPending ? requests : [...requests, WITHDRAWN, DECLINED],
      },
    };
    const single = pathname.match(/^\/api\/v1\/requests\/(\d)$/);
    const all = [...requests, WITHDRAWN, DECLINED] as { id: string }[];
    const answer = single
      ? all.find(({ id }) => id === single[1])
      : answers[pathname];
    return new Response(JSON.stringify(answer));
  });
});

it("names one's own personal project, and that of others by their email", async () => {
  projects = [{ id: "9", name: "ada@example.com", is_personal: true }];
  requests = [
    { ...TIME, project_name: "ada@example.com" },
    {
      ...PULSES,
      wish: { kind: "pulses", project_id: "8" },
      project_name: "hedy@example.com",
    },
  ];
  renderAlone(<ApprovalsPage />);

  expect(await screen.findByRole("row", { name: /for Personal/ })).toBeVisible();
  expect(screen.getByRole("row", { name: /for hedy@example.com/ })).toBeVisible();
});

it("lists what is pending, the oldest first, and what is resolved", async () => {
  renderAlone(<ApprovalsPage />);

  const pending = (await screen.findAllByRole("row")).slice(1);
  expect(pending).toHaveLength(2);
  expect(pending[0]).toHaveTextContent(/Pulse access.*Chemistry––hedy@example.com/);
  expect(pending[1]).toHaveTextContent(/Time.*Chemistry–1 hgrace@example.com/);

  await userEvent.click(screen.getByRole("tab", { name: "Resolved" }));
  await screen.findByRole("columnheader", { name: "Status" });
  const resolved = screen.getAllByRole("row").slice(1);
  expect(resolved).toHaveLength(1);
  expect(resolved[0]).toHaveTextContent("rejected");
});

it("shows the chip and the time of a booking, and no project if it is for none", async () => {
  requests = [BOOKING];
  renderAlone(<ApprovalsPage />);

  const row = await screen.findByRole("row", { name: /^Booking for loke/ });
  expect(row).toHaveTextContent(/–loke–grace@example.com/);
  await userEvent.click(row);

  const panel = await screen.findByRole("dialog");
  expect(panel).toHaveTextContent(/Chiploke.*Start.*10:00.*End.*12:00/);
  expect(panel).not.toHaveTextContent("Project");
});

it("marks the digital twin of a request though the chip is gone", async () => {
  requests = [{ ...BOOKING, twin_of: "thor" }];
  renderAlone(<ApprovalsPage />);

  const row = await screen.findByRole("row", { name: /^Booking for loke/ });
  expect(row).toHaveTextContent("lokeDigital twin");
  await userEvent.click(row);
  expect(await screen.findByRole("dialog")).toHaveTextContent("ChiplokeDigital twin");
  await userEvent.click(screen.getByRole("button", { name: "Approve" }));

  expect(
    await screen.findByRole("dialog", { name: "Approve booking request? Digital twin" }),
  ).toBeVisible();
});

it("says who resolved a request", async () => {
  renderAlone(<ApprovalsPage />);
  await userEvent.click(await screen.findByRole("tab", { name: "Resolved" }));
  await userEvent.click((await screen.findAllByRole("row"))[1]);

  const panel = await screen.findByRole("dialog");
  expect(panel).toHaveTextContent("Resolved byroot@example.com");
});

it.each([
  [TIME, "time request", "Jobs of “Chemistry” can use 1 h more on the chips."],
  [PULSES, "pulse access request", "Jobs of “Chemistry” can set the pulses themselves."],
  [
    { ...TIME, wish: { kind: "membership", project_id: "9" } },
    "project access request",
    "grace@example.com joins “Chemistry”, and their jobs use its time.",
  ],
  [
    { ...TIME, wish: { kind: "new-project", name: "Chemistry", qpu_seconds: 3600 } },
    "project creation request",
    "grace@example.com becomes the owner of “Chemistry”, with 1 h on the chips.",
  ],
  [
    { ...TIME, wish: { kind: "calibration", device: "loke" }, project_name: "" },
    "calibration access request",
    "grace@example.com can book “loke” for calibration, each time with an approval.",
  ],
  [BOOKING, "booking request", "Nothing of others runs on “loke” from"],
])("says what one gives before one approves it: %#", async (request, title, effect) => {
  requests = [request];
  renderAlone(<ApprovalsPage />);
  await userEvent.click((await screen.findAllByRole("row"))[1]);

  await userEvent.click(await screen.findByRole("button", { name: "Approve" }));

  const question = screen.getByRole("dialog", { name: `Approve ${title}?` });
  expect(question).toHaveTextContent(effect);
  expect(sent).toEqual([]);
  await userEvent.click(within(question).getByRole("button", { name: "Approve" }));
  await vi.waitFor(() => expect(sent).toEqual([{ is_granted: true, answer: "" }]));
});

it.each([
  ["one who owns no project", { id: "me", is_admin: false }, [], undefined],
  ["one with only their own project", { id: "me", is_admin: false }, [{ ...OWN, is_personal: true }], undefined],
  ["an owner", { id: "me", is_admin: false }, [OWN], "Approvals 2"],
  ["an administrator", { id: "me", is_admin: true }, [], "Approvals 2"],
])("shows %s how much is pending, if anything can be", async (_, person, owned, text) => {
  me = person;
  projects = owned;

  renderAlone(<Links />);

  expect(await screen.findByText(/^Dashboard/)).toBeVisible();
  if (text) expect(await screen.findByText(text)).toBeVisible();
  else expect(screen.queryByText(/^Approvals/)).not.toBeInTheDocument();
});

function Links() {
  const links = useNavLinks();
  return links.map(({ to, text, count }) => (
    <p key={to}>
      {text} {count}
    </p>
  ));
}

function renderAlone(element: React.ReactElement) {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter>
        <Suspense>{element}</Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
