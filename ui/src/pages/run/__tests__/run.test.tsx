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

import { EditorView } from "@codemirror/view";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Suspense } from "react";
import { createMemoryRouter, RouterProvider } from "react-router-dom";
import { beforeEach, expect, it, vi } from "vitest";
import { RunPage } from "..";
import { useRunPageStore } from "../run-page-state";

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
const FILE = {
  id: "5",
  path: "pairs/bell.qasm",
  bytes: 8,
  revision: 0,
  created_at: "2026-01-01T00:00:00Z",
  updated_at: "2026-01-01T00:00:00Z",
};
const FILES = { files: [FILE], used_bytes: 8, max_bytes: 20 << 20 };
const VERSION = {
  id: "9",
  file_id: "5",
  content: "h q[0];",
  message: "Half a turn",
  author: "ada@example.com",
  created_at: "2026-01-01T00:00:00Z",
};
const JOB = {
  job_id: "7",
  user_id: "grace",
  project_id: "1",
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
const MEASUREMENT = {
  name: "circuit0_measurement0",
  circuit: "flip",
  circuit_index: 0,
  qubit: "q0",
  clbit: 0,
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
  "GET /jobs/7/measurements": [MEASUREMENT],
  "GET /jobs/7/measurements/circuit0_measurement0": {
    i: [0.9, 1.1, 1, -1],
    q: [0, 0.1, -0.1, 0],
    count: 4,
    stride: 1,
  },
  "GET /jobs/7/circuits": {
    job_id: "7",
    params: { circuits: [{ name: "flip", qasm: "x q[0];" }], shots: 4 },
  },
  "POST /devices/loke/check": { faults: [] },
  "GET /projects/1/files": FILES,
  "GET /projects/1/files/5": { ...FILE, content: "h q[0];" },
  "GET /projects/1/files/5/changes": [],
  "POST /projects/1/files/5/cursor": {},
  "GET /projects/1/files/5/versions": { data: [VERSION] },
  "GET /projects/1/files/5/versions/9": VERSION,
  "POST /projects/1/files/5/versions": VERSION,
  "POST /jobs": { job_id: "7", access_token: "secret" },
  "POST /uploads": {},
  "DELETE /jobs/7": {},
};

let answers: Record<string, unknown>;
/** The requests that the cloud refuses, with the status of its answer. */
let refused: Record<string, number>;
/** The requests that change something, in order. */
let sent: string[];
const FIRST_STATE = useRunPageStore.getInitialState();

beforeEach(() => {
  useRunPageStore.setState(FIRST_STATE);
  useRunPageStore.getState().openFile("1", "5");
  answers = { ...ANSWERS };
  refused = {};
  sent = [];
  fetch.mockImplementation(async ({ method, url }) => {
    const path = new URL(url).pathname.replace("/api/v1", "");
    const request = `${method} ${path}`;
    if (method !== "GET" && !path.endsWith("/cursor")) sent.push(request);
    const answer = JSON.stringify(await answers[request]);
    return new Response(answer, { status: refused[request] ?? 200 });
  });
});

it("checks a file, keeps a version of it, runs that, and opens its job", async () => {
  renderPage();

  await runFile();

  const row = await screen.findByRole("row", { name: /^1 3 75.0%/ });
  expect(row).toBeVisible();
  expect(sent).toEqual([
    "POST /devices/loke/check",
    "POST /projects/1/files/5/versions",
    "POST /jobs",
    "POST /uploads",
  ]);
});

it("runs a file only once the editor has it", async () => {
  let load = (_file: unknown) => {};
  answers["GET /projects/1/files/5"] = new Promise((resolve) => (load = resolve));
  renderPage();
  const run = await screen.findByRole("button", { name: "Run" });
  expect(run).toBeDisabled();

  load({ ...FILE, content: "h q[0];" });

  await vi.waitFor(() => expect(run).toBeEnabled());
});

it("shows a lock in place of the files of an encrypted project that is not unlocked", async () => {
  const project = { id: "1", is_personal: true, is_active: true };
  answers["GET /projects"] = { data: [{ ...project, is_encrypted: true }] };
  const encryption = { is_encrypted: true, obstacle: "locked", waiting: [] };
  answers["GET /projects/1/encryption"] = encryption;
  renderPage();

  expect(await screen.findByLabelText("Passphrase")).toBeVisible();
  const asked = fetch.mock.calls.map(([{ url }]) => new URL(url).pathname);
  expect(asked).not.toContain("/api/v1/projects/1/files");
});

it("sends nothing to a chip with another computer until one accepts that", async () => {
  const project = { id: "1", is_personal: true, is_active: true };
  answers["GET /projects"] = { data: [{ ...project, is_encrypted: true }] };
  const changed = { device: "loke", fingerprint: "0123456789abcdef" };
  const encryption = { is_encrypted: true, waiting: [], changed_devices: [] };
  const path = "/projects/1/encryption";
  answers[`GET ${path}`] = { ...encryption, changed_devices: [changed] };
  answers[`PUT ${path}/devices/loke`] = {};
  renderPage();

  await runFile();
  const dialog = await screen.findByRole("dialog");
  expect(dialog).toHaveTextContent("01234567 89abcdef");
  expect(sent).toEqual([]);
  answers[`GET ${path}`] = encryption;
  await userEvent.click(within(dialog).getByRole("button", { name: "Accept" }));
  await vi.waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await runFile();

  await vi.waitFor(() => expect(sent).toContain("POST /uploads"));
  expect(sent[0]).toBe(`PUT ${path}/devices/loke`);
});

it("says why a job does not open, and for what one waits", async () => {
  const locked_reason = "the project is encrypted";
  const locked = { ...JOB, circuit_name: undefined, result: undefined };
  const waiting = { status: "pending", is_waiting_for_key: true };
  answers["GET /jobs/7"] = { ...locked, ...waiting, locked_reason };
  renderPage("/?job=7");

  expect(await screen.findByText(locked_reason)).toBeVisible();
  expect(screen.getByText("Waiting for")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Save to files" })).toBeNull();
  expect(screen.queryByRole("link", { name: "Download" })).toBeNull();
  expect(screen.getByRole("button", { name: "Cancel job" })).toBeVisible();
});

it("makes no job of a circuit that the chip would not run", async () => {
  const fault = { message: "there is no gate foo", line: 3, column: 0 };
  answers["POST /devices/loke/check"] = { faults: [fault] };
  renderPage();

  await runFile();

  expect(await screen.findByRole("alert")).toHaveTextContent(fault.message);
  expect(sent).toEqual(["POST /devices/loke/check"]);
});

it("shows the circuit of the file in front beside it, until one closes it", async () => {
  const other = { ...FILE, id: "6", path: "flip.qasm" };
  answers["GET /projects/1/files"] = { ...FILES, files: [FILE, other] };
  answers["GET /projects/1/files/6"] = { ...other, content: "x q[0];" };
  answers["POST /projects/1/files/6/cursor"] = {};
  useRunPageStore.getState().openFile("1", "6");
  useRunPageStore.getState().openFile("1", "5");
  renderPage();
  await waitForEditor();
  const file = screen.getByRole("tabpanel", { name: FILE.path });
  const editor = findEditor(file);
  const button = screen.getByRole("button", { name: "Circuit" });
  expect(screen.queryByRole("region", { name: "Circuit" })).toBeNull();

  await userEvent.click(button);

  expect(button).toHaveAttribute("aria-pressed", "true");
  const circuit = screen.getByRole("region", { name: "Circuit" });
  expect(within(circuit).getByRole("group")).toBeVisible();
  // the editor is the same, with what can be undone in it
  expect(file).toBeInTheDocument();
  expect(findEditor(file)).toBe(editor);
  await userEvent.click(screen.getByRole("tab", { name: "flip.qasm" }));
  expect(screen.getByRole("region", { name: "Circuit" })).toBeVisible();

  await userEvent.click(screen.getByRole("button", { name: "Close circuit" }));

  expect(screen.queryByRole("region", { name: "Circuit" })).toBeNull();
  expect(button).toHaveFocus();
});

it("gives the focus to the button Circuit also if the circuit was there from the start", async () => {
  useRunPageStore.getState().openFile("1", "5");
  useRunPageStore.getState().setSplitView("circuit");
  renderPage();

  await userEvent.click(
    await screen.findByRole("button", { name: "Close circuit" }),
  );

  expect(screen.getByRole("button", { name: "Circuit" })).toHaveFocus();
});

it("opens a program of a tutorial as a new file, and leaves the tutorial there", async () => {
  const taken = { ...FILE, id: "6", path: "coin.qasm" };
  answers["GET /projects/1/files"] = { ...FILES, files: [FILE, taken] };
  answers["POST /projects/1/files"] = { ...FILE, id: "7", path: "coin-2.qasm" };
  renderPage();

  await userEvent.click(
    await screen.findByRole("button", { name: "Tutorials" }),
  );
  await userEvent.click(
    screen.getByRole("button", { name: "A coin in the air" }),
  );
  await userEvent.click(screen.getByRole("button", { name: "Open coin.qasm" }));

  await vi.waitFor(() =>
    expect(useRunPageStore.getState().openFiles["1"].ids).toContain("7"),
  );
  const creation = fetch.mock.calls.find(
    ([{ method, url }]) => method === "POST" && url.endsWith("/files"),
  )!;
  const created = await creation[0].json();
  expect(created.content).toMatch("h q;");
  expect(created.path).not.toBe("coin.qasm");
  expect(
    screen.getByRole("heading", { name: "A coin in the air" }),
  ).toBeVisible();

  await userEvent.click(screen.getByRole("button", { name: "Back" }));
  expect(screen.getByRole("heading", { name: "beginner" })).toBeVisible();
  await userEvent.click(
    screen.getByRole("button", { name: "Close tutorials" }),
  );
  expect(screen.getByRole("button", { name: "Tutorials" })).toHaveFocus();
});

it("keeps the focus on what opens a program, and opens it once", async () => {
  let answer = (_file: object) => {};
  answers["POST /projects/1/files"] = new Promise((resolve) => {
    answer = resolve;
  });
  useRunPageStore.setState({ splitView: "tutorials", tutorialId: "1-coin" });
  renderPage();

  const button = await screen.findByRole("button", { name: "Open coin.qasm" });
  await userEvent.click(button);
  await userEvent.click(button);
  expect(button).toHaveFocus();
  answer({ ...FILE, id: "7", path: "coin.qasm" });

  expect(await screen.findByText("Opened coin.qasm")).toBeInTheDocument();
  expect(sent).toEqual(["POST /projects/1/files"]);
});

it("leaves the focus where it is when a tutorial is there from the start", async () => {
  useRunPageStore.setState({ splitView: "tutorials", tutorialId: "1-coin" });
  renderPage();

  await screen.findByRole("heading", { name: "A coin in the air" });
  expect(document.body).toHaveFocus();
});

it("shows the list in place of a tutorial that is no more", async () => {
  useRunPageStore.setState({ splitView: "tutorials", tutorialId: "0-gone" });
  renderPage();

  expect(
    await screen.findByRole("button", { name: "A coin in the air" }),
  ).toBeVisible();
  expect(
    screen.queryByRole("button", { name: "Back" }),
  ).not.toBeInTheDocument();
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

it("keeps the circuit of a job as a file, and opens it", async () => {
  const kept = { ...FILE, id: "6", path: "flip.qasm" };
  answers["POST /projects/1/files"] = kept;
  answers["GET /projects/1/files/6"] = { ...kept, content: "x q[0];" };
  answers["POST /projects/1/files/6/cursor"] = {};
  renderPage("/?job=7");
  const keep = await screen.findByRole("button", { name: "Save to files" });
  answers["GET /projects/1/files"] = { ...FILES, files: [FILE, kept] };

  await userEvent.click(keep);

  const tab = await screen.findByRole("tab", { name: "flip.qasm" });
  expect(tab).toHaveAttribute("aria-selected", "true");
  expect(sent).toEqual(["POST /projects/1/files"]);
  expect(screen.getByLabelText("Shots")).toHaveValue(4);
});

it("runs a file that there is no room to keep a version of, and says so", async () => {
  refused["POST /projects/1/files/5/versions"] = 409;
  renderPage();
  await waitForEditor();
  expect(screen.queryByText("Storage full")).not.toBeInTheDocument();
  answers["GET /projects/1/files"] = { ...FILES, max_bytes: 15 };

  await runFile();

  await vi.waitFor(() => expect(sent).toContain("POST /uploads"));
  expect(await screen.findByText("Storage full")).toBeVisible();
});

it("warns that there is no room for another version, and leads to more", async () => {
  answers["GET /projects/1/files"] = { ...FILES, max_bytes: 15 };
  renderPage();

  const warning = await screen.findByRole("status");

  expect(warning).toHaveTextContent("Storage full");
  const link = within(warning).getByRole("link", { name: "Request storage" });
  expect(link).toHaveAttribute("href", "/requests?new=storage&project=1");
});

it("makes one job at a time, whatever one types meanwhile", async () => {
  renderPage();
  await screen.findByRole("tabpanel", { name: FILE.path });
  const run = screen.getByRole("button", { name: "Run" });
  answers["POST /devices/loke/check"] = new Promise(() => {});
  await runFile();

  await userEvent.type(screen.getByLabelText("Shots"), "2{Enter}");

  expect(run).toBeDisabled();
  expect(sent).toEqual(["POST /devices/loke/check"]);
});

it("takes the files of a git repository, and says which it refused", async () => {
  const refusal = { path: "code.qasm", detail: "expected ';'", line: 2 };
  const answer = { files: [FILE], refused: [refusal] };
  answers["POST /projects/1/files/bundle"] = answer;
  renderPage();

  const input = await screen.findByLabelText("Files to upload");
  await userEvent.upload(input, new File(["# v2"], "old.bundle"));

  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent("code.qasm: line 2: expected ';'");
  expect(sent).toEqual(["POST /projects/1/files/bundle"]);
});

it("opens a file, and closes it", async () => {
  useRunPageStore.setState({ ...FIRST_STATE, isPanelFull: true });
  renderPage();
  expect(await screen.findByText("No file open")).toBeVisible();
  expect(screen.getByRole("button", { name: "Run" })).toBeDisabled();

  await userEvent.click(screen.getByRole("button", { name: "bell.qasm" }));
  expect(screen.getByRole("tab", { name: "bell.qasm" })).toBeVisible();
  expect(useRunPageStore.getState().isPanelFull).toBe(false);

  await userEvent.click(
    screen.getByRole("button", { name: "Close bell.qasm" }),
  );
  expect(screen.getByText("No file open")).toBeVisible();
});

it("asks before it closes a file that the cloud did not take", async () => {
  refused["POST /projects/1/files/5/changes"] = 409;
  answers["POST /projects/1/files/5/changes"] = { detail: "no room" };
  renderPage();
  const panel = await screen.findByRole("tabpanel", { name: FILE.path });
  const editor = await vi.waitFor(() => findEditor(panel));
  editor.dispatch({ changes: { from: 0, insert: "// " } });
  expect(
    await screen.findByText("no room", {}, { timeout: 3000 }),
  ).toBeVisible();

  await userEvent.click(
    screen.getByRole("button", { name: "Close bell.qasm" }),
  );
  expect(screen.getByRole("dialog")).toHaveTextContent("is not saved");
  await userEvent.click(screen.getByRole("button", { name: "Close anyway" }));

  expect(await screen.findByText("No file open")).toBeVisible();
});

it("begins a project that has no files with an example", async () => {
  useRunPageStore.setState(FIRST_STATE);
  answers["GET /projects/1/files"] = { ...FILES, files: [] };
  answers["POST /projects/1/files"] = FILE;
  renderPage();
  const example = await screen.findByRole("button", { name: "Example" });
  expect(screen.getByText("No files")).toBeVisible();
  await userEvent.click(example);

  await vi.waitFor(() => expect(sent).toEqual(["POST /projects/1/files"]));
});

it("makes, renames and deletes a file", async () => {
  answers["POST /projects/1/files"] = FILE;
  answers["PATCH /projects/1/files/5"] = FILE;
  answers["DELETE /projects/1/files/5"] = {};
  renderPage();

  await userEvent.click(
    await screen.findByRole("button", { name: "New file" }),
  );
  await userEvent.type(screen.getByLabelText("Name"), "flip{Enter}");
  await vi.waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await chooseInMenu("Rename");
  await userEvent.type(screen.getByLabelText("Name"), "{Enter}");
  await vi.waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await chooseInMenu("Delete");
  await userEvent.click(screen.getByRole("button", { name: "Delete" }));

  await vi.waitFor(() =>
    expect(sent).toEqual([
      "POST /projects/1/files",
      "PATCH /projects/1/files/5",
      "DELETE /projects/1/files/5",
    ]),
  );
});

it("uploads files, and says why one is refused", async () => {
  answers["POST /projects/1/files"] = {
    detail: "expected ';'",
    line: 2,
  };
  refused["POST /projects/1/files"] = 422;
  renderPage();

  await userEvent.upload(
    await screen.findByLabelText("Files to upload"),
    new File(["import numpy as np"], "not.qasm"),
  );

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "not.qasm: line 2: expected ';'",
  );
});

it("saves a version with a message", async () => {
  renderPage();

  await userEvent.click(
    await screen.findByRole("button", { name: "Save version" }),
  );
  await userEvent.type(screen.getByLabelText("Message"), "Flip{Enter}");

  await vi.waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(sent).toEqual(["POST /projects/1/files/5/versions"]);
});

it("restores a version, after one of what is there", async () => {
  const older = { ...VERSION, content: "x q[0];" };
  answers["GET /projects/1/files/5/versions/9"] = older;
  answers["POST /projects/1/files/5/changes"] = FILE;
  renderPage();
  await waitForEditor();

  await userEvent.click(
    await screen.findByRole("button", { name: /Half a turn/ }),
  );
  await userEvent.click(await screen.findByRole("button", { name: "Restore" }));

  await vi.waitFor(() =>
    expect(sent).toEqual([
      "POST /projects/1/files/5/versions",
      "POST /projects/1/files/5/changes",
    ]),
  );
});

it("shows nothing without a project", async () => {
  answers["GET /projects"] = { data: [] };
  renderPage();

  expect(await screen.findByText("No project")).toBeVisible();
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

it("draws the shots that the counts of a job were told from", async () => {
  const user = userEvent.setup();
  renderPage("/?job=7");

  await user.click(await screen.findByRole("tab", { name: "Raw" }));

  const chart = await screen.findByRole("img", { name: "flip · q0 → bit 0" });
  expect(chart.querySelectorAll("circle")).toHaveLength(4);
  expect(screen.getByText("Outcome 1")).toBeVisible();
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

it("shows an administrator whose the job of another is, and only lets them cancel it", async () => {
  answers["GET /me"] = { id: "root", is_admin: true };
  answers["GET /users"] = {
    data: [{ id: "grace", email: "grace@example.com" }],
  };
  answers["GET /projects"] = {
    data: [
      { id: "1", name: "root@example.com", is_personal: true, is_active: true },
      { id: "2", name: "Notes", is_personal: false, is_active: true },
    ],
  };
  const { job_id, user_id, device, created_at } = JOB;
  const overview = { job_id, user_id, project_id: "2", device, created_at };
  answers["GET /jobs/7"] = { ...overview, circuit_count: 3, status: "pending" };
  const queryClient = renderPage("/?job=7");

  const details = (await screen.findByText("Circuits")).closest("dl")!;
  await vi.waitFor(() =>
    expect(details).toHaveTextContent(
      "Usergrace@example.comProjectNotesCircuits3Chiploke",
    ),
  );
  expect(screen.getByRole("button", { name: "Cancel job" })).toBeVisible();

  answers["GET /jobs/7"] = {
    ...overview,
    circuit_count: 0,
    status: "successful",
  };
  await queryClient.invalidateQueries({ queryKey: ["jobs"] });
  await screen.findByText("successful");
  expect(details).toHaveTextContent("ProjectNotesCircuits0Chip");
  for (const name of ["Cancel job", "Delete", "Download", "Save to files"]) {
    expect(screen.queryByText(name)).not.toBeInTheDocument();
  }
});

it("sends the files that a circuit includes", async () => {
  const gates = { ...FILE, id: "6", path: "pairs/gates.qasm" };
  const qasm = 'include "gates.qasm";\nflip q[0];';
  answers["GET /projects/1/files"] = { ...FILES, files: [FILE, gates] };
  answers["GET /projects/1/files/5"] = { ...FILE, content: qasm };
  const flip = "gate flip a { x a; }";
  answers["GET /projects/1/files/6"] = { ...gates, content: flip };
  renderPage();

  await runFile();

  await vi.waitFor(() => expect(sent).toContain("POST /uploads"));
  const check = fetch.mock.calls
    .map(([request]) => request)
    .find(({ url }) => url?.endsWith("/check"))!;
  expect((await check.json()).params.circuits[0]).toEqual({
    name: "bell",
    qasm,
    includes: { "gates.qasm": flip },
  });
});

it("shows an administrator the last calibration of the chip", async () => {
  const calibration = {
    id: "3",
    status: "finished",
    started_at: "2027-01-01T12:00:00Z",
    recipe: "readout",
  };
  answers["GET /me"] = { id: "grace", is_admin: true };
  answers["GET /devices/loke/recalibrations"] = { data: [calibration] };
  answers["GET /devices/loke/recipes"] = [];
  answers["GET /devices/loke/recalibrations/3/nodes"] = [];
  renderPage();

  await userEvent.click(
    await screen.findByRole("tab", { name: "Calibration" }),
  );

  const panel = await screen.findByRole("tabpanel", { name: "Calibration" });
  expect(panel).toHaveTextContent(/loke.*readout/);
});

it("shows others no calibration", async () => {
  useRunPageStore.getState().showInPanel("calibration");
  renderPage();

  const tab = await screen.findByRole("tab", { name: "Results" });

  expect(tab).toHaveAttribute("aria-selected", "true");
  expect(screen.queryByRole("tab", { name: "Calibration" })).toBeNull();
});

it("writes the same run in Python", async () => {
  renderPage();

  await screen.findByRole("tabpanel", { name: FILE.path });
  await userEvent.click(await screen.findByRole("button", { name: "Python" }));

  expect(screen.getByText(/get_backend\("loke"\)/)).toHaveTextContent(
    "shots=1024",
  );
});

/** Runs the file in front, once its editor is there. */
async function runFile() {
  await waitForEditor();
  await userEvent.click(screen.getByRole("button", { name: "Run" }));
}

async function waitForEditor() {
  await vi.waitFor(() =>
    expect(
      document.querySelector("[role=tabpanel] div")?.shadowRoot,
    ).toBeTruthy(),
  );
}

async function chooseInMenu(item: string) {
  await userEvent.click(
    screen.getByRole("button", { name: `More: ${FILE.path}` }),
  );
  await userEvent.click(await screen.findByRole("menuitem", { name: item }));
}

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

/** Finds the editor in an element, which is in a shadow root. */
function findEditor(element: HTMLElement): EditorView {
  const host = [...element.querySelectorAll("*")].find(
    ({ shadowRoot }) => shadowRoot,
  );
  const dom = host!.shadowRoot!.querySelector<HTMLElement>(".cm-editor");
  return EditorView.findFromDOM(dom!)!;
}
