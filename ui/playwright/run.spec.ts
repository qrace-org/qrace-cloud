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

import { expect, type Page, test } from "@playwright/test";
import { logIn } from "./utils/login";

const FLIP_CIRCUIT = [
  "OPENQASM 3.0;",
  'include "stdgates.inc";',
  "qubit[1] q;",
  "bit[1] c;",
  "x q[0];",
  "c[0] = measure q[0];",
];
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
  await page.getByLabel("Name").fill("flip");
  await page.getByLabel("Shots").fill("100");
  await writeCircuit(page, FLIP_CIRCUIT);

  await page.getByRole("button", { name: "Run" }).click();

  const job = page.getByRole("row", { name: /flip/ });
  await expect(job).toContainText("successful", { timeout: RUN_TIMEOUT });
  // the qubit is read as 1 but for the noise of the simulated chip
  const flipped = page.getByRole("row", { name: /^1 / });
  await expect(flipped).toContainText(/\d\d\.\d%|100\.0%/);

  const downloading = page.waitForEvent("download");
  await page.getByRole("link", { name: "Download" }).click();
  expect((await downloading).suggestedFilename()).toMatch(/\.npz$/);
  expect(errors).toEqual([]);
});

test("runs the circuit that is there from the beginning", async ({ page }) => {
  test.setTimeout(2 * RUN_TIMEOUT);
  await openRunPage(page, "emmy@example.com");

  await page.getByRole("button", { name: "Run" }).click();

  const job = page.getByRole("row", { name: /bell/ });
  await expect(job).toContainText("successful", { timeout: RUN_TIMEOUT });
});

test("marks what the chip would not run, and makes no job of it", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await openRunPage(page, "maria@example.com");
  await writeCircuit(page, BROKEN_CIRCUIT);

  await page.getByRole("button", { name: "Run" }).click();

  await expect(page.getByRole("alert")).toContainText("';'");
  await expect(page.locator(".cm-lintRange-error")).toBeVisible();
  await expect(page.locator(".cm-lint-marker-error")).toBeVisible();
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

async function openRunPage(page: Page, email: string) {
  await logIn(page, email);
  const isListening = page.waitForResponse("/api/v1/events");
  await page.goto("/run");
  await isListening;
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
