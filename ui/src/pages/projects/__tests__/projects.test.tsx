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
  member_count: 1,
};
const SHARED = {
  ...PERSONAL,
  id: "2",
  name: "Chemistry",
  owner_id: "hedy",
  is_personal: false,
  is_pulse_allowed: false,
  member_count: 2,
};
const OWN = { ...SHARED, id: "4", name: "Optics", description: "Light", owner_id: "grace" };
const DISABLED = { ...SHARED, id: "3", name: "Course", is_active: false };
const ANSWERS: Record<string, unknown> = {
  "/me": { id: "grace" },
  "/privacy": { device_retention: { job_days: 14 } },
  "/me/passphrase": { is_set: false, is_unlocked: false },
  "/projects": { data: [SHARED, DISABLED, OWN, PERSONAL] },
  "/projects/2/members": [
    { user_id: "grace", email: "grace@example.com" },
    { user_id: "hedy", email: "hedy@example.com" },
  ],
  "/projects/3/members": [],
  "/projects/4/members": [{ user_id: "grace", email: "grace@example.com" }],
};

beforeEach(() => {
  fetch.mockImplementation(async ({ url }) => {
    const path = new URL(url).pathname.replace("/api/v1", "");
    return new Response(JSON.stringify(ANSWERS[path]));
  });
});

it("lists the projects with their time and members, and what one is in them", async () => {
  renderPage();

  const rows = (await screen.findAllByRole("row")).slice(1);
  expect(rows[0]).toHaveTextContent(/Personal.*1.5 min.*1.*Owner.*active/);
  expect(rows[1]).toHaveTextContent(/Chemistry.*1.5 min.*2.*Member.*active/);
  expect(rows[2]).toHaveTextContent(/Course.*Member.*disabled/);
});

it("offers a member to leave, and nothing that only the owner may do", async () => {
  renderPage();

  await userEvent.click(await screen.findByText("Chemistry"));

  expect(await screen.findByText("hedy@example.com")).toBeVisible();
  expect(screen.getByRole("button", { name: "Leave project" })).toBeVisible();
  for (const name of ["Add member", "More for grace@example.com", "Edit", "Delete project"]) {
    expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
  }
  expect(screen.getByRole("link", { name: "Request pulses" })).toHaveAttribute(
    "href",
    "/requests?new=pulses&project=2",
  );
});

it("renames a project of one's own", async () => {
  renderPage();
  await userEvent.click(await screen.findByText("Optics"));

  await userEvent.click(screen.getByRole("button", { name: "Edit" }));
  await userEvent.type(screen.getByLabelText("Name"), " 2{Enter}");

  await vi.waitFor(async () => {
    const requests = fetch.mock.calls.map(([request]) => request);
    const change = requests.find(({ method }) => method === "PATCH")!;
    expect(change.url).toMatch(/\/projects\/4$/);
    expect(await change.clone().json()).toEqual({ name: "Optics 2", description: "Light" });
  });
});

it("confirms a member who waits once their code was compared", async () => {
  const encrypted = { ...OWN, is_encrypted: true };
  const waiting = [
    { user_id: "hedy", email: "hedy@example.com", code: "ABCD-EFGH" },
    { user_id: "ada", email: "ada@example.com" },
  ];
  const answers: Record<string, unknown> = {
    ...ANSWERS,
    "/projects": { data: [encrypted] },
    "/projects/4/encryption": { is_encrypted: true, project_code: "WXYZ", waiting },
  };
  fetch.mockClear();
  fetch.mockImplementation(async ({ url, method }) => {
    if (method === "PUT") return new Response(null, { status: 204 });
    return Response.json(answers[new URL(url).pathname.replace("/api/v1", "")]);
  });
  renderPage();
  await userEvent.click(await screen.findByText("Optics"));
  expect(await screen.findByText("WXYZ")).toBeVisible();
  expect(screen.getByText("No passphrase")).toBeVisible();
  const name = "Confirm ada@example.com";
  expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();

  await userEvent.click(screen.getByRole("button", { name: "Confirm hedy@example.com" }));
  const question = await screen.findByRole("dialog", { name: /ABCD-EFGH/ });
  await userEvent.click(within(question).getByRole("button", { name: "Confirm" }));

  await vi.waitFor(async () => {
    const requests = fetch.mock.calls.map(([request]) => request);
    const change = requests.find(({ method }) => method === "PUT")!;
    expect(change.url).toMatch(/\/projects\/4\/encryption\/members\/hedy$/);
    expect(await change.clone().json()).toEqual({ code: "ABCD-EFGH" });
  });
});

it("encrypts a project once its owner has given their passphrase and says yes", async () => {
  const passphrase = { is_set: true, is_unlocked: false };
  const sent = answerWith({ "/me/passphrase": passphrase }, () => {
    passphrase.is_unlocked = true;
  });
  renderPage();
  await userEvent.click(await screen.findByText("Optics"));

  const toggle = await screen.findByRole("switch", { name: "Encryption" });
  await vi.waitFor(() => expect(toggle).toBeEnabled());
  await userEvent.click(toggle);
  await userEvent.type(await screen.findByLabelText("Passphrase"), "correct{Enter}");
  const question = await screen.findByRole("dialog", { name: "Encrypt project “Optics”?" });
  expect(question).toHaveTextContent("Old backups stay readable");
  const copies = "may keep a copy of deleted jobs for up to 14 days.";
  await vi.waitFor(() => expect(question).toHaveTextContent(copies));
  await userEvent.click(within(question).getByRole("button", { name: "Encrypt" }));

  await vi.waitFor(() =>
    expect(sent).toEqual([
      ["/me/passphrase/unlock", { passphrase: "correct" }],
      ["/projects/4/encryption", { is_encrypted: true }],
    ]),
  );
});

it("asks in red before it stops encrypting a project", async () => {
  const sent = answerWith({
    "/me/passphrase": { is_set: true, is_unlocked: true },
    "/projects": { data: [{ ...OWN, is_encrypted: true }] },
    "/projects/4/encryption": { is_encrypted: true, waiting: [] },
  });
  renderPage();
  await userEvent.click(await screen.findByText("Optics"));

  const toggle = await screen.findByRole("switch", { name: "Encryption" });
  await vi.waitFor(() => expect(toggle).toBeEnabled());
  expect(toggle).toBeChecked();
  await userEvent.click(toggle);
  const confirm = await screen.findByRole("button", { name: "Stop encrypting" });
  expect(confirm).toHaveClass("bg-destructive");
  await userEvent.click(confirm);

  const body = { is_encrypted: false };
  await vi.waitFor(() => expect(sent).toEqual([["/projects/4/encryption", body]]));
});

it("shows a member whether a project is encrypted, and which chip it waits for", async () => {
  answerWith({
    "/projects": { data: [{ ...SHARED, is_encrypted: true, has_clear_copies: true }] },
    "/projects/2/encryption": {
      is_encrypted: true,
      waiting: [],
      devices_with_copies: ["loke", "thor"],
    },
    "/devices": {
      data: [
        { name: "loke", is_online: false, twin_of: "thor" },
        { name: "thor", is_online: true },
      ],
    },
  });
  renderPage();

  await userEvent.click(await screen.findByText("Chemistry"));

  const waited = await screen.findByText(/\(offline\)$/);
  expect(waited).toHaveTextContent("lokeDigital twin (offline)");
  expect(screen.getByText("Enabled")).toBeVisible();
  expect(screen.queryByRole("switch")).not.toBeInTheDocument();
});

it("has no members in one's personal project, which cannot be left", async () => {
  renderPage();

  await userEvent.click(await screen.findByText("Personal"));

  expect(screen.getByRole("link", { name: "Request time" })).toBeVisible();
  expect(within(screen.getByRole("dialog")).queryByText("Members")).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /project$|^Edit$/ })).not.toBeInTheDocument();
  expect(screen.queryByRole("link", { name: "Request pulses" })).not.toBeInTheDocument();
});

it("offers nothing to ask for a project that is not active", async () => {
  renderPage();

  await userEvent.click(await screen.findByText("Course"));

  expect(await screen.findByRole("button", { name: "Leave project" })).toBeVisible();
  expect(screen.queryByRole("link", { name: /^Request/ })).not.toBeInTheDocument();
});

/** Has the cloud answer with more than usual. Gives the changes that are sent from then on, with their bodies. */
function answerWith(more: Record<string, unknown>, onChange = () => {}) {
  const sent: [string, unknown][] = [];
  const answers = { ...ANSWERS, ...more };
  fetch.mockImplementation(async (request) => {
    const path = new URL(request.url).pathname.replace("/api/v1", "");
    if (request.method === "GET") return Response.json(answers[path]);
    sent.push([path, await request.json()]);
    onChange();
    return new Response(null, { status: 204 });
  });
  return sent;
}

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
