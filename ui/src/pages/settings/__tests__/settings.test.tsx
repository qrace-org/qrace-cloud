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
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Suspense } from "react";
import { createMemoryRouter, RouterProvider } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { SettingsPage } from "..";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const PERSONAL = { id: "1", name: "x", owner_id: "grace", is_personal: true };
const OWNED = { ...PERSONAL, id: "2", name: "Chemistry", is_personal: false };
const JOINED = { ...OWNED, id: "3", name: "Physics", owner_id: "hedy" };

let projects: object[];
let lost: object[];
let sent: unknown[];
let isMailSent: boolean;
let isPassphraseSet: boolean;

beforeEach(() => {
  projects = [PERSONAL, JOINED];
  lost = [];
  sent = [];
  isMailSent = true;
  isPassphraseSet = false;
  fetch.mockImplementation(async (request) => {
    const path = new URL(request.url).pathname.replace("/api/v1", "");
    if (request.method === "PUT") sent.push(await request.json());
    if (request.method === "POST") {
      sent.push(await request.json());
      isPassphraseSet = true;
      const answer = { recovery_code: "0123-4567" };
      return new Response(JSON.stringify(answer), { status: 201 });
    }
    if (request.method === "DELETE") sent.push(`delete ${path}`);
    const answers: Record<string, unknown> = {
      "/me": { id: "grace", email: "grace@example.com", is_in_statistics: true },
      "/me/mail": { is_sent: isMailSent, refused: ["time"] },
      "/projects": { data: projects },
      "/me/lost-projects": lost,
      "/me/passphrase": { is_set: isPassphraseSet, is_unlocked: false },
    };
    return new Response(JSON.stringify(answers[path]));
  });
});

it("sends the whole choice of mail with each change, one after the other", async () => {
  renderPage();

  expect(await screen.findByRole("switch", { name: "Email: Time" })).not.toBeChecked();
  await userEvent.click(screen.getByRole("switch", { name: "Email: Approvals" }));
  await userEvent.click(screen.getByRole("switch", { name: "Email: Time" }));

  expect(screen.getByRole("switch", { name: "Email: Approvals" })).not.toBeChecked();
  expect(screen.getByRole("switch", { name: "Email: Time" })).toBeChecked();
  await vi.waitFor(() =>
    expect(sent).toEqual([{ refused: ["time", "request"] }, { refused: ["request"] }]),
  );
});

it("offers no choice of mail where the cloud sends none", async () => {
  isMailSent = false;
  renderPage();

  expect(await screen.findByRole("heading", { name: "Settings" })).toBeVisible();
  expect(screen.queryByText("Notifications")).not.toBeInTheDocument();
});

it("sets a passphrase that one types twice, and shows the recovery code once", async () => {
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Set passphrase" }));
  await userEvent.type(screen.getByLabelText("New passphrase"), "too short");
  await userEvent.click(screen.getByRole("button", { name: "Set" }));
  expect(await screen.findByText("Min 15 characters")).toBeVisible();
  expect(screen.getByText("Not the same")).toBeVisible();
  for (const label of ["New passphrase", "Repeat"]) {
    await userEvent.clear(screen.getByLabelText(label));
    await userEvent.type(screen.getByLabelText(label), "correct horse battery");
  }
  await userEvent.click(screen.getByRole("button", { name: "Set" }));

  expect(await screen.findByText("0123-4567")).toBeVisible();
  expect(sent).toEqual([{ passphrase: "correct horse battery" }]);
  await userEvent.keyboard("{Escape}");
  expect(await screen.findByText("Close without copying?")).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
  await userEvent.click(screen.getByRole("button", { name: "Done" }));
  expect(await screen.findByRole("button", { name: "Change passphrase" })).toBeVisible();
  expect(screen.queryByText("0123-4567")).not.toBeInTheDocument();
});

it("replaces a lost passphrase with the recovery code", async () => {
  isPassphraseSet = true;
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Recover passphrase" }));
  await userEvent.type(screen.getByLabelText("Recovery code"), "89ab-cdef");
  for (const label of ["New passphrase", "Repeat"]) {
    await userEvent.type(screen.getByLabelText(label), "correct horse battery");
  }
  await userEvent.click(screen.getByRole("button", { name: "Recover" }));

  expect(await screen.findByText("0123-4567")).toBeVisible();
  expect(sent).toEqual([{ recovery_code: "89ab-cdef", passphrase: "correct horse battery" }]);
});

it("asks before one leaves the page without a recovery code that is not copied", async () => {
  isPassphraseSet = true;
  const router = renderPage();
  await userEvent.click(await screen.findByRole("button", { name: "Renew recovery code" }));
  await userEvent.type(screen.getByLabelText("Passphrase"), "correct horse battery");
  await userEvent.click(screen.getByRole("button", { name: "Renew" }));
  expect(await screen.findByText("0123-4567")).toBeVisible();

  act(() => void router.navigate("/projects"));
  expect(await screen.findByText("Close without copying?")).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.getByText("0123-4567")).toBeVisible();
  act(() => void router.navigate("/projects"));
  const question = await screen.findByRole("dialog", { name: "Close without copying?" });
  await userEvent.click(within(question).getByText("Close", { selector: "button" }));

  expect(await screen.findByText("the projects")).toBeVisible();
});

it("deletes the account once one confirms", async () => {
  vi.spyOn(window.location, "assign").mockImplementation(() => {});
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Delete account" }));
  expect(screen.getByRole("dialog", { name: "Delete account?" })).toBeVisible();
  expect(sent).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "Delete" }));

  await vi.waitFor(() => expect(window.location.assign).toHaveBeenCalledWith("/login"));
  expect(sent).toEqual(["delete /me"]);
});

it("names the projects that nobody can open once the account is gone", async () => {
  lost = [{ id: "3", name: "Physics", has_others: true }];
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Delete account" }));

  const warning = /last one who can open “Physics”: confirm another member there first/;
  expect(screen.getByText(warning)).toBeVisible();
  expect(screen.getByRole("button", { name: "Delete" })).toBeEnabled();
});

it("does not count projects of one's own as lost with the account", async () => {
  lost = [{ id: "1", name: "x", has_others: false }];
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Delete account" }));

  expect(screen.queryByText(/last one who can open/)).not.toBeInTheDocument();
});

it("sends the last one who can open a project to confirm a member before the passphrase goes", async () => {
  isPassphraseSet = true;
  lost = [
    { id: "3", name: "Physics", has_others: true },
    { id: "1", name: "x", has_others: false },
  ];
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Delete passphrase" }));
  const reason = /^Nobody else can open “Physics”: confirm another member first, or have it deleted/;
  expect(screen.getByText(reason)).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "View" }));

  expect(await screen.findByText("the projects")).toBeVisible();
  expect(sent).toEqual([]);
});

it("names the projects that are lost with the passphrase", async () => {
  isPassphraseSet = true;
  lost = [{ id: "1", name: "x", has_others: false }];
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Delete passphrase" }));
  expect(screen.getByText("No member can open “Personal” again.")).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Delete" }));

  await vi.waitFor(() => expect(sent).toEqual(["delete /me/passphrase"]));
});

it("sends an owner to give their projects away first", async () => {
  projects = [PERSONAL, OWNED, JOINED];
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Delete account" }));
  expect(screen.getByText("Transfer or delete “Chemistry” first.")).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "View" }));

  expect(await screen.findByText("the projects")).toBeVisible();
  expect(sent).toEqual([]);
});

function renderPage() {
  const router = createMemoryRouter(
    [
      { path: "/settings", element: <SettingsPage /> },
      { path: "/projects", element: <p>the projects</p> },
    ],
    { initialEntries: ["/settings"] },
  );
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Suspense>
        <RouterProvider router={router} />
      </Suspense>
    </QueryClientProvider>,
  );
  return router;
}
