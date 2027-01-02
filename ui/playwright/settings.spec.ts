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


import { readFileSync } from "node:fs";
import { type Page, expect, test } from "@playwright/test";
import { logIn } from "./utils/login";
import { createProject } from "./utils/projects";

test("chooses the mail that one gets, and whether one is in the statistics", async ({
  page,
}) => {
  await logIn(page, "rosalind@example.com");
  await page.getByRole("button", { name: "Account" }).click();
  await page.getByRole("menuitem", { name: "Settings" }).click();
  await expect(page).toHaveURL("/settings");

  for (const name of ["Email: Announcements", "Statistics"]) {
    const isSaved = page.waitForResponse((response) => response.request().method() === "PUT");
    await page.getByRole("switch", { name }).click();
    expect((await isSaved).ok()).toBe(true);
  }
  await page.reload();

  await expect(page.getByRole("switch", { name: "Email: Announcements" })).not.toBeChecked();
  await expect(page.getByRole("switch", { name: "Email: Requests" })).toBeChecked();
  await expect(page.getByRole("switch", { name: "Statistics" })).not.toBeChecked();
});

test("exports what the cloud holds about one", async ({ page }, testInfo) => {
  await logIn(page, "barbara@example.com");
  await page.goto("/settings");

  const isDownloaded = page.waitForEvent("download");
  await page.getByRole("link", { name: "Export" }).click();
  const download = await isDownloaded;

  expect(download.suggestedFilename()).toBe("qrace-data.json");
  const file = testInfo.outputPath("data.json");
  await download.saveAs(file);
  const data = JSON.parse(readFileSync(file, "utf-8"));
  expect(data.user.email).toBe("barbara@example.com");
  expect(data.bookings).toEqual([{ device: "sim_2q", bookings: [] }]);
  expect(data.missing_devices).toEqual([]);
});

test("comes back with the recovery code after one has lost one's passphrase", async ({
  page,
}) => {
  await logIn(page, "mileva@example.com");
  await page.goto("/settings");
  await page.getByRole("button", { name: "Set passphrase" }).click();
  await choosePassphrase(page, "correct horse battery");
  await page.getByRole("button", { name: "Set", exact: true }).click();
  const code = await page.getByText(/^([0-9a-f]{4}-){7}[0-9a-f]{4}$/).innerText();
  await page.getByRole("button", { name: "Done" }).click();

  await page.getByRole("button", { name: "Recover passphrase" }).click();
  await page.getByRole("textbox", { name: "Recovery code" }).fill(code);
  await choosePassphrase(page, "staple battery horse");
  await page.getByRole("button", { name: "Recover", exact: true }).click();
  const next = page.getByText(/^([0-9a-f]{4}-){7}[0-9a-f]{4}$/);
  await expect(next).not.toHaveText(code);
  await page.getByRole("button", { name: "Done" }).click();

  // the one from after the loss is the one that holds
  await page.getByRole("button", { name: "Change passphrase" }).click();
  await page.getByRole("textbox", { name: "Current passphrase" }).fill("staple battery horse");
  await choosePassphrase(page, "battery staple horse");
  await page.getByRole("button", { name: "Change", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("deletes one's account, once nobody needs its projects", async ({
  page,
  browser,
}) => {
  await logIn(page, "emmy@example.com");
  await createProject(browser, "Symmetry", "emmy@example.com");
  await page.goto("/settings");
  await page.getByRole("button", { name: "Delete account" }).click();
  await expect(page.getByText("Transfer or delete “Symmetry” first.")).toBeVisible();
  await page.getByRole("button", { name: "View" }).click();
  await page.getByRole("row", { name: "Symmetry" }).click();
  await page.getByRole("button", { name: "Delete project" }).click();
  await page.getByRole("button", { name: "Delete", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await page.goto("/settings");
  await page.getByRole("button", { name: "Delete account" }).click();
  await page.getByRole("button", { name: "Delete", exact: true }).click();

  await expect(page).toHaveURL("/login");
  expect((await page.request.get("/api/v1/me")).status()).toBe(401);
});

async function choosePassphrase(page: Page, passphrase: string) {
  await page.getByRole("textbox", { name: "New passphrase" }).fill(passphrase);
  await page.getByRole("textbox", { name: "Repeat" }).fill(passphrase);
}
