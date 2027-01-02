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

import { readFile } from "node:fs/promises";
import { type Browser, expect, type Page, test } from "@playwright/test";
import { CLOUD_URL } from "./cloud/addresses";
import { logIn } from "./utils/login";
import { createProject } from "./utils/projects";

const FLIP_CIRCUIT = [
  "OPENQASM 3.0;",
  'include "stdgates.inc";',
  "qubit[1] q;",
  "bit[1] c;",
  "x q[0];",
  "c[0] = measure q[0];",
];
const FLIP_GATE = "gate flip a { x a; }";
const BROKEN_CIRCUIT = ["OPENQASM 3.0;", "qubit[1] q;", "x q[0]", "bit[1] c;"];
// a job is compiled and simulated, which takes seconds
const RUN_TIMEOUT = 60_000;

test("runs a circuit, and shows and downloads what it measured", async ({
  page,
}) => {
  test.setTimeout(2 * RUN_TIMEOUT);
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await openRunPage(page, "lise@example.com");
  await createFile(page, "flip");
  await page.getByLabel("Shots").fill("100");
  await writeCircuit(page, FLIP_CIRCUIT);

  await page.getByRole("button", { name: "Run" }).click();

  await expect(page.getByText("Successful")).toBeVisible({
    timeout: RUN_TIMEOUT,
  });
  // the qubit is read as 1 but for the noise of the simulated chip
  const flipped = page.getByRole("row", { name: /^1 / });
  await expect(flipped).toContainText(/\d\d\.\d%|100\.0%/);

  const downloading = page.waitForEvent("download");
  await page.getByRole("link", { name: "Download" }).click();
  expect((await downloading).suggestedFilename()).toMatch(/\.npz$/);
  expect(errors).toEqual([]);
});

test("runs the example, and lists its job", async ({ page }) => {
  test.setTimeout(2 * RUN_TIMEOUT);
  await openRunPage(page, "emmy@example.com");
  await page.getByRole("button", { name: "Example" }).click();

  await page.getByRole("button", { name: "Run" }).click();

  await expect(page.getByText("Successful")).toBeVisible({
    timeout: RUN_TIMEOUT,
  });
  await page.getByRole("tab", { name: "Jobs" }).click();
  const job = page.getByRole("row", { name: /bell/ });
  await expect(job).toContainText("successful");
});

test("runs a file with another that it includes", async ({ page }) => {
  test.setTimeout(2 * RUN_TIMEOUT);
  const flipped = [
    'include "lib/gates.qasm";',
    "qubit[1] q;",
    "bit[1] c;",
    "flip q[0];",
    "c[0] = measure q[0];",
  ];
  await openRunPage(page, "amalie@example.com");
  await page.getByLabel("Files to upload").setInputFiles([
    { name: "gates.qasm", mimeType: "", buffer: toBuffer([FLIP_GATE]) },
    { name: "flipped.qasm", mimeType: "", buffer: toBuffer(flipped) },
  ]);
  await page.getByRole("button", { name: "More: gates.qasm" }).click();
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("lib/gates.qasm");
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("button", { name: "lib", exact: true }),
  ).toBeVisible();
  await page.getByRole("button", { name: "flipped.qasm", exact: true }).click();

  await page.getByRole("button", { name: "Run" }).click();

  await expect(page.getByText("Successful")).toBeVisible({
    timeout: RUN_TIMEOUT,
  });
});

test("marks what the chip would not run, and makes no job of it", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await openRunPage(page, "maria@example.com");
  await createFile(page, "broken");
  await writeCircuit(page, BROKEN_CIRCUIT);

  await page.getByRole("button", { name: "Run" }).click();

  await expect(page.getByRole("alert")).toContainText("';'");
  await expect(page.locator(".cm-lintRange-error")).toBeVisible();
  await expect(page.locator(".cm-lint-marker-error")).toBeVisible();
  await page.getByRole("tab", { name: "Jobs" }).click();
  await expect(page.getByRole("cell", { name: "No jobs" })).toBeVisible();
  expect(errors).toEqual([]);
});

test("marks a mistake as it is typed, finishes a word, says what a gate is, and formats", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (["error", "warning"].includes(message.type()))
      errors.push(message.text());
  });
  await openRunPage(page, "chien@example.com");
  await createFile(page, "typed");
  await writeCircuit(page, ["qubit[2] pair;", "hadamard   pair[0];"]);

  await page.keyboard.type("cx pai");
  await page.getByRole("option", { name: "pair" }).click();
  await expect(page.locator(".cm-line").last()).toHaveText("cx pair");
  await page.keyboard.type("[0], pair[1];");

  await expect(page.locator(".cm-lintRange-error")).toHaveText("hadamard");
  await page.getByText("cx", { exact: true }).hover();
  await expect(page.locator(".cm-lsp-hover-tooltip")).toContainText(
    "gate cx c, t",
  );
  await page.keyboard.press("Shift+Alt+F");
  await expect(page.locator(".cm-line").nth(1)).toHaveText(/hadamard pair/);
  expect(errors).toEqual([]);
});

test("draws the circuit of a file beside it, as it is typed", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await openRunPage(page, "maud@example.com");
  await createFile(page, "pair");
  await writeCircuit(page, ["qubit[2] q;", "h q[0];"]);
  const button = page.getByRole("button", { name: "Circuit", exact: true });
  const pane = page.getByRole("region", { name: "Circuit" });
  const circuit = pane.getByRole("img", { name: "pair.qasm" });

  await button.focus();
  await page.keyboard.press("Enter");
  await expect(circuit.getByText("H", { exact: true })).toBeVisible();

  await page.locator(".cm-content").click();
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.type("z q");
  await expect(circuit).toHaveAccessibleName("pair.qasm, outdated");
  await expect(circuit.getByText("H", { exact: true })).toBeVisible();
  await page.keyboard.type("[1];");
  await expect(circuit).toHaveAccessibleName("pair.qasm");
  await expect(circuit.getByText("Z", { exact: true })).toBeVisible();

  // below the editor on a phone
  await page.setViewportSize({ width: 375, height: 800 });
  await expect(circuit).toBeVisible();
  // the two are side by side until the page has heard of its new width
  await expect(async () => {
    const editorBox = (await page.locator(".cm-editor").boundingBox())!;
    const circuitBox = (await circuit.boundingBox())!;
    expect(circuitBox.y).toBeGreaterThan(editorBox.y + editorBox.height);
  }).toPass({ timeout: 5_000 });

  await page.getByRole("button", { name: "Close circuit" }).press("Enter");
  await expect(pane).toBeHidden();
  expect(errors).toEqual([]);
});

test("shows a name that looks like markup beside the editor as the words that it is", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  page.on("dialog", (dialog) => errors.push(dialog.message()));
  const name = "<img src=x onerror=alert(1)><script>alert(2)</script>";
  await openRunPage(page, "maud@example.com");
  await createFile(page, "hostile");
  await writeCircuit(page, [`include "${name}";`, "qubit q;", "h q;"]);

  await page.getByRole("button", { name: "Circuit", exact: true }).click();

  const pane = page.getByRole("region", { name: "Circuit" });
  await expect(pane.getByRole("alert")).toContainText(name);
  await expect(pane.locator("img, script")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("uploads circuits but nothing else, and downloads them", async ({
  page,
}) => {
  await openRunPage(page, "ida@example.com");

  await page.getByLabel("Files to upload").setInputFiles([
    { name: "flip.qasm", mimeType: "", buffer: toBuffer(FLIP_CIRCUIT) },
    { name: "code.qasm", mimeType: "", buffer: toBuffer(["import os as o"]) },
  ]);

  await expect(page.getByRole("alert")).toContainText("code.qasm: line 1");
  await expect(page.getByRole("button", { name: /\.qasm/ })).toHaveCount(2);
  const downloading = page.waitForEvent("download");
  await page.getByRole("button", { name: "More: flip.qasm" }).click();
  await page.getByRole("menuitem", { name: "Download" }).click();
  const download = await downloading;
  expect(download.suggestedFilename()).toBe("flip.qasm");
  expect(await readFile(await download.path(), "utf8")).toBe(
    FLIP_CIRCUIT.join("\n"),
  );
  const archiving = page.waitForEvent("download");
  await page.getByRole("button", { name: "Download all" }).click();
  await page.getByRole("menuitem", { name: "Files" }).click();
  expect((await archiving).suggestedFilename()).toBe("files.zip");
  const bundling = page.waitForEvent("download");
  await page.getByRole("button", { name: "Download all" }).click();
  await page.getByRole("menuitem", { name: "Git repository" }).click();
  const bundle = await (await bundling).path();
  await page.getByRole("button", { name: "More: flip.qasm" }).click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await page.getByRole("button", { name: "Delete" }).click();
  await expect(page.getByText("No files")).toBeVisible();

  await page.getByLabel("Files to upload").setInputFiles({
    name: "files.bundle",
    mimeType: "",
    buffer: await readFile(bundle),
  });

  await expect(
    page.getByRole("button", { name: "flip.qasm", exact: true }),
  ).toBeVisible();
});

test("keeps versions of a file, compares one with it, and restores it", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await openRunPage(page, "vera@example.com");
  await createFile(page, "flip");
  await writeCircuit(page, FLIP_CIRCUIT);
  await page.keyboard.press("ControlOrMeta+s");
  await page.getByLabel("Message").fill("It flips");
  await page.keyboard.press("Enter");
  const version = page.getByRole("button", { name: /It flips/ });
  await expect(version).toContainText("vera@example.com");
  await writeCircuit(page, BROKEN_CIRCUIT);

  await version.click();

  const comparison = page.getByRole("group", { name: "Comparison" });
  await expect(comparison.locator(".cm-changedLine").first()).toBeVisible();
  await page.getByRole("button", { name: "Restore" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.locator(".cm-content")).toContainText("c[0] = measure");
  await expect(
    page.getByRole("region", { name: "History" }).getByRole("listitem"),
  ).toHaveCount(2);
  expect(errors).toEqual([]);
});

test("lets two write in one file at once, who see each other", async ({
  browser,
}) => {
  const [chien, lise] = await Promise.all([
    openWindow(browser, "chien@example.com"),
    openWindow(browser, "lisa@example.com"),
  ]);
  const id = await createProject(browser, "Pairs", "chien@example.com");
  const added = await chien.request.post(`/api/v1/projects/${id}/members`, {
    headers: { Origin: CLOUD_URL },
    data: { email: "lisa@example.com" },
  });
  expect(added.ok()).toBe(true);
  await chooseProject(chien, "Pairs");
  await createFile(chien, "shared");
  await chooseProject(lise, "Pairs");
  await lise.getByRole("button", { name: "shared.qasm", exact: true }).click();

  await writeCircuit(chien, ["OPENQASM 3.0;"]);
  const ofLise = lise.locator(".cm-content");
  await expect(ofLise).toContainText("OPENQASM 3.0;");
  await expect(lise.locator(".cm-other-name")).toHaveText("chien");

  await ofLise.click();
  await lise.keyboard.press("ControlOrMeta+End");
  await lise.keyboard.type("qubit q;");
  await expect(chien.locator(".cm-content")).toContainText("qubit q;");
  await expect(chien.locator(".cm-other-name")).toHaveText("lisa");
  await chien.context().close();
  await lise.context().close();
});

test("saves what was typed offline, also after one has gone to another page", async ({
  page,
  context,
}) => {
  await openRunPage(page, "maria@example.com");
  await createFile(page, "offline");
  const menu = page.getByRole("navigation").first();
  // both pages are loaded before the network is gone
  await menu.getByRole("link", { name: "Dashboard" }).click();
  await menu.getByRole("link", { name: "Run", exact: true }).click();
  await expect(page.locator(".cm-content")).toBeVisible();
  await context.setOffline(true);
  await writeCircuit(page, ["qubit q;"]);
  await menu.getByRole("link", { name: "Dashboard" }).click();

  const saving = page.waitForResponse(/\/changes$/, { timeout: 20_000 });
  await context.setOffline(false);
  await saving;

  await menu.getByRole("link", { name: "Run", exact: true }).click();
  await expect(page.locator(".cm-content")).toContainText("qubit q;");
});

test("asks before it closes a file that is not saved", async ({
  page,
  context,
}) => {
  await openRunPage(page, "maria@example.com");
  await createFile(page, "lost");
  await context.setOffline(true);
  await writeCircuit(page, ["qubit q;"]);
  await expect(page.getByRole("alert")).toBeVisible();

  await page.getByRole("button", { name: "Close lost.qasm" }).click();
  await page.getByRole("button", { name: "Close anyway" }).click();

  await expect(page.getByRole("tab", { name: "lost.qasm" })).toBeHidden();
});

async function openWindow(browser: Browser, email: string): Promise<Page> {
  const page = await (await browser.newContext()).newPage();
  await openRunPage(page, email);
  return page;
}

async function openRunPage(page: Page, email: string) {
  await logIn(page, email);
  const isListening = page.waitForResponse("/api/v1/events");
  await page.goto("/run");
  await isListening;
}

function toBuffer(lines: string[]): Buffer {
  return Buffer.from(lines.join("\n"));
}

async function chooseProject(page: Page, name: string) {
  await page.getByRole("combobox", { name: "Project" }).click();
  await page.getByRole("option", { name }).click();
}

async function createFile(page: Page, name: string) {
  await page.getByRole("button", { name: "New file" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill(name);
  await page.getByRole("button", { name: "Create" }).click();
  await expect(page.getByRole("tab", { name: `${name}.qasm` })).toBeVisible();
}

/** Types the circuit in place of the one that is there. Escape closes what the editor suggests. */
async function writeCircuit(page: Page, lines: string[]) {
  await page.locator(".cm-content").click();
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.press("Delete");
  for (const line of lines) {
    await page.keyboard.type(line);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Enter");
  }
}
