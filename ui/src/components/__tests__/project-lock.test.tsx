// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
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
import { MemoryRouter } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { ProjectLock } from "../project-lock";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const CODE = "ABCD-EFGH-JKLM-NPQR";

/** What the cloud says of the project. */
let encryption: Record<string, unknown>;
/** The requests that change something, with their bodies. */
let sent: [string, unknown][];
/** What the cloud says once one of these was taken. */
let next: Record<string, unknown>;
let status: number;

beforeEach(() => {
  encryption = { is_encrypted: true, waiting: [] };
  next = encryption;
  sent = [];
  status = 204;
  fetch.mockClear();
  fetch.mockImplementation(async (request) => {
    if (request.method === "GET") return Response.json(encryption);
    const path = new URL(request.url).pathname.replace("/api/v1", "");
    sent.push([`${request.method} ${path}`, await request.json()]);
    if (status !== 204) return Response.json({ detail: "wrong" }, { status });
    encryption = next;
    return new Response(null, { status });
  });
});

it("asks for the passphrase in place of what is locked, and then shows that", async () => {
  encryption = { ...encryption, obstacle: "locked" };
  renderLock();
  const field = await screen.findByLabelText("Passphrase");
  expect(field).toHaveAttribute("type", "password");
  expect(screen.queryByText("bell.qasm")).not.toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();

  await userEvent.type(field, "correct horse battery{Enter}");

  expect(await screen.findByText("bell.qasm")).toBeVisible();
  const body = { passphrase: "correct horse battery" };
  expect(sent).toEqual([["POST /me/passphrase/unlock", body]]);
});

it("says that the owner has still to open a project", async () => {
  encryption = { ...encryption, obstacle: "unopened" };
  renderLock();

  expect(await screen.findByText(/owner .* has to open it/)).toBeVisible();
  expect(screen.queryByText("bell.qasm")).not.toBeInTheDocument();
});

it("says that a passphrase is wrong, and stays locked", async () => {
  encryption = { ...encryption, obstacle: "locked" };
  status = 403;
  renderLock();

  const field = await screen.findByLabelText("Passphrase");
  await userEvent.type(field, "wrong{Enter}");

  expect(await screen.findByRole("alert")).toHaveTextContent("wrong");
  expect(screen.queryByText("bell.qasm")).not.toBeInTheDocument();
});

it("leads who has no passphrase to where one sets it", async () => {
  encryption = { ...encryption, obstacle: "no-passphrase" };
  renderLock();

  const link = await screen.findByRole("link", { name: "Set passphrase" });
  expect(link).toHaveAttribute("href", "/settings");
});

it("shows a new member the code that another one compares", async () => {
  encryption = { ...encryption, obstacle: "unconfirmed", own_code: CODE };
  renderLock();

  expect(await screen.findByText(CODE)).toBeVisible();
  expect(screen.queryByRole("button", { name: "Accept" })).toBeNull();
});

it("takes the key of the project only once its code was compared", async () => {
  encryption = { ...encryption, obstacle: "unaccepted", project_code: CODE };
  renderLock();

  await userEvent.click(await screen.findByRole("button", { name: "Accept" }));
  const dialog = await screen.findByRole("dialog");
  expect(dialog).toHaveTextContent(CODE);
  expect(sent).toEqual([]);
  const accept = within(dialog).getByRole("button", { name: "Accept" });
  await userEvent.click(accept);

  expect(await screen.findByText("bell.qasm")).toBeVisible();
  expect(sent).toEqual([["PUT /projects/1/encryption/key", { code: CODE }]]);
});

it("shows the code of another key that the project has got meanwhile", async () => {
  encryption = { ...encryption, obstacle: "unaccepted", project_code: CODE };
  status = 409;
  renderLock();
  await userEvent.click(await screen.findByRole("button", { name: "Accept" }));
  const dialog = await screen.findByRole("dialog");
  encryption = { ...encryption, project_code: "WXYZ" };

  const accept = within(dialog).getByRole("button", { name: "Accept" });
  await userEvent.click(accept);

  expect(await within(dialog).findByRole("alert")).toBeVisible();
  await vi.waitFor(() => expect(dialog).toHaveTextContent("WXYZ"));
  expect(dialog).not.toHaveTextContent(CODE);
});

it("asks nothing about a project that is not encrypted", () => {
  renderLock(false);

  expect(screen.getByText("bell.qasm")).toBeVisible();
  expect(fetch).not.toHaveBeenCalled();
});

function renderLock(is_encrypted = true) {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter>
        <ProjectLock project={{ id: "1", is_encrypted }}>bell.qasm</ProjectLock>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
