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

import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { ADMINISTRATOR } from "./cloud/addresses";
import { logIn } from "./utils/login";

test("adds a chip, moves it to another computer and deletes it", async ({
  page,
}) => {
  await logIn(page, ADMINISTRATOR);
  await page.goto("/chips");
  await page.getByRole("button", { name: "New chip" }).click();
  await page.getByLabel("Name", { exact: true }).fill("sim_2q");
  await page.getByRole("button", { name: "Create" }).click();
  await expect(page.getByRole("alert")).toHaveText("sim_2q is there already");
  await page.getByLabel("Name", { exact: true }).fill("thor");
  await page.getByRole("button", { name: "Create" }).click();
  await register(page);
  await page.getByRole("button", { name: "Done" }).click();

  await page.getByRole("link", { name: "thor" }).click();
  await expect(page.getByRole("main").getByText("offline")).toBeVisible();
  await page.getByRole("button", { name: "New token" }).click();
  await register(page);
  await page.getByRole("button", { name: "Done" }).click();

  await page.getByRole("button", { name: "Delete" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(page).toHaveURL("/chips");
  await expect(page.getByRole("link", { name: "sim_2q" })).toBeVisible();
  await expect(page.getByRole("link", { name: "thor" })).toBeHidden();
});

test("offers none of it to others", async ({ page }) => {
  await logIn(page, "hedy@example.com");
  await page.goto("/chips");
  await expect(page.getByRole("link", { name: "sim_2q" })).toBeVisible();
  await expect(page.getByRole("button", { name: "New chip" })).toBeHidden();

  await page.goto("/chips/sim_2q");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("sim_2q");
  await expect(page.getByRole("button", { name: "New token" })).toBeHidden();
  await expect(page.getByRole("button", { name: "Delete" })).toBeHidden();
});

/** Runs the command that the panel shows, as a new computer, and waits until the panel knows. */
async function register(page: Page) {
  const panel = page.getByRole("dialog");
  await expect(panel.getByText("pending")).toBeVisible();
  const command = await panel.locator("pre").innerText();
  const [program, ...words] = command.split(" ");
  const folder = mkdtempSync(join(tmpdir(), "qrace-runner-"));
  const path = [process.env.QRACE_PROGRAMS, process.env.PATH];
  try {
    execFileSync(program, [...words, "--device", "sim_1q", "--folder", folder], {
      env: { ...process.env, PATH: path.filter(Boolean).join(delimiter) },
    });
  } finally {
    rmSync(folder, { recursive: true });
  }
  await expect(panel.getByText("registered")).toBeVisible();
}
