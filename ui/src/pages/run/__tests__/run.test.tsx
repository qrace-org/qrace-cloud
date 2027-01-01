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
import { createMemoryRouter, RouterProvider } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { RunPage } from "..";
import { FIRST_DRAFT, saveDraft } from "../draft";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const CHIP = {
  name: "loke",
  number_of_qubits: 2,
  is_online: true,
  is_enabled: true,
};
const JOB = {
  job_id: "7",
  device: "loke",
  circuit_name: "flip",
  shots: 4,
  status: "successful",
  qpu_seconds: 2,
  created_at: "2026-01-01T00:00:00Z",
  circuit_count: 1,
  circuits_url: "/api/v1/jobs/7/circuits",
  download_url: "/api/v1/jobs/7/data",
  result: {
    memory: [["0x1", "0x1", "0x1", "0x0"]],
    meas_level: 2,
    circuits: [{ name: "flip", num_clbits: 1 }],
  },
};
const ANSWERS: Record<string, unknown> = {
  "GET /me": { id: "grace" },
  "GET /projects": {
    data: [
      {
        id: "1",
        name: "grace@example.com",
        is_personal: true,
        is_active: true,
      },
    ],
  },
  "GET /devices": { data: [CHIP] },
  "GET /jobs": { data: [JOB] },
  "GET /jobs/7": JOB,
  "GET /jobs/7/circuits": {
    job_id: "7",
    params: { circuits: [{ name: "flip", qasm: "x q[0];" }], shots: 4 },
  },
  "POST /devices/loke/check": { faults: [] },
  "POST /jobs": { job_id: "7", access_token: "secret" },
  "POST /uploads": {},
  "DELETE /jobs/7": {},
};

let answers: Record<string, unknown>;
/** The requests that change something, in order. */
let sent: string[];

beforeEach(() => {
  saveDraft(FIRST_DRAFT);
  answers = { ...ANSWERS };
  sent = [];
  fetch.mockImplementation(async ({ method, url }) => {
    const path = new URL(url).pathname.replace("/api/v1", "");
    const request = `${method} ${path}`;
    if (method !== "GET") sent.push(request);
    return new Response(JSON.stringify(answers[request]));
  });
});

it("checks a circuit, runs it, and opens its job", async () => {
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Run" }));

  const row = await screen.findByRole("row", { name: /^1 3 75.0%/ });
  expect(row).toBeVisible();
  expect(sent).toEqual([
    "POST /devices/loke/check",
    "POST /jobs",
    "POST /uploads",
  ]);
});

it("makes no job of a circuit that the chip would not run", async () => {
  const fault = { message: "there is no gate foo", line: 3, column: 0 };
  answers["POST /devices/loke/check"] = { faults: [fault] };
  renderPage();

  await userEvent.click(await screen.findByRole("button", { name: "Run" }));

  expect(await screen.findByRole("alert")).toHaveTextContent(fault.message);
  expect(sent).toEqual(["POST /devices/loke/check"]);
});

it("runs nothing on a chip that is offline", async () => {
  answers["GET /devices"] = { data: [{ ...CHIP, is_online: false }] };
  renderPage();

  expect(await screen.findByRole("button", { name: "Run" })).toBeDisabled();
  expect(screen.getByText("offline")).toBeVisible();
});

it("says when a job that waits is likely to start", async () => {
  const starts_at = new Date(Date.now() + 10.5 * 60_000).toISOString();
  answers["GET /jobs/7"] = { ...JOB, status: "pending", result: undefined };
  answers["GET /jobs/7/estimate"] = { starts_at };
  renderPage("/?job=7");

  expect(await screen.findByText("Estimated start")).toBeVisible();
  expect(screen.getByText("In 10 min")).toBeVisible();
});

it("puts the circuit of a job into the editor only when one asks", async () => {
  renderPage("/?job=7");
  const edit = await screen.findByRole("button", { name: "Edit" });
  expect(screen.getByLabelText("Name")).toHaveValue("bell");

  await userEvent.click(edit);

  await vi.waitFor(() =>
    expect(screen.getByLabelText("Name")).toHaveValue("flip"),
  );
  expect(screen.getByLabelText("Shots")).toHaveValue(4);
  await userEvent.click(screen.getByRole("tab", { name: "Python" }));
  expect(screen.getByText(/x q\[0\];/)).toBeVisible();
});

it("makes one job at a time, whatever one types meanwhile", async () => {
  renderPage();
  const run = await screen.findByRole("button", { name: "Run" });
  fetch.mockReturnValueOnce(new Promise(() => {}));
  await userEvent.click(run);

  await userEvent.type(screen.getByLabelText("Name"), "2{Enter}");

  expect(run).toBeDisabled();
  expect(sent).toEqual([]);
});

it("runs nothing without a project", async () => {
  answers["GET /projects"] = { data: [] };
  renderPage();

  expect(await screen.findByRole("button", { name: "Run" })).toBeDisabled();
  expect(screen.getByText("No project")).toBeVisible();
});

it("says what is wrong with the number of shots", async () => {
  renderPage();
  const shots = await screen.findByLabelText("Shots");
  await userEvent.clear(shots);
  await userEvent.type(shots, "1.5{Enter}");

  expect(await screen.findByText("Must be a whole number")).toBeVisible();
  expect(sent).toEqual([]);
});

it("does not ask to delete a job that ends while one is asked to cancel it", async () => {
  answers["GET /jobs/7"] = { ...JOB, status: "executing", result: null };
  const queryClient = renderPage("/?job=7");
  await userEvent.click(
    await screen.findByRole("button", { name: "Cancel job" }),
  );
  expect(screen.getByRole("dialog")).toBeVisible();

  answers["GET /jobs/7"] = JOB;
  await queryClient.invalidateQueries({ queryKey: ["jobs"] });

  await vi.waitFor(() =>
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
  );
});

it("says why a job failed", async () => {
  answers["GET /jobs/7"] = {
    ...JOB,
    status: "failed",
    result: null,
    failure_reason: "the chip was recalibrated",
  };
  renderPage("/?job=7");

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "the chip was recalibrated",
  );
});

it("deletes a job once that is confirmed, and closes it", async () => {
  renderPage("/?job=7");
  await userEvent.click(await screen.findByRole("button", { name: "Delete" }));
  expect(sent).toEqual([]);

  const dialog = within(screen.getByRole("dialog"));
  await userEvent.click(dialog.getByRole("button", { name: "Delete" }));

  expect(await screen.findByText("No job selected")).toBeVisible();
  expect(sent).toEqual(["DELETE /jobs/7"]);
});

it("writes the same run in Python", async () => {
  renderPage();

  await userEvent.click(await screen.findByRole("tab", { name: "Python" }));

  expect(screen.getByText(/get_backend\("loke"\)/)).toHaveTextContent(
    "shots=1024",
  );
});

function renderPage(address = "/") {
  const queryClient = new QueryClient();
  render(
    <QueryClientProvider client={queryClient}>
      <Suspense>
        <RouterProvider
          router={createMemoryRouter([{ path: "/", element: <RunPage /> }], {
            initialEntries: [address],
          })}
        />
      </Suspense>
    </QueryClientProvider>,
  );
  return queryClient;
}
