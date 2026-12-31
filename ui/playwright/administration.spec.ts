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
import { ADMINISTRATOR } from "./cloud/addresses";
import { logIn } from "./utils/login";

test("switches a chip off and on again", async ({ page }) => {
  await openChip(page);

  await page.getByRole("button", { name: "Disable" }).click();
  await confirm(page, "Disable");
  await expect(page.getByRole("main").getByText("disabled")).toBeVisible();
  await expect(page.getByRole("button", { name: "Run Full" })).toBeDisabled();

  await page.getByRole("button", { name: "Enable" }).click();
  await expect(page.getByRole("main").getByText("online")).toBeVisible();
});

test("schedules calibrations, runs one and cancels it", async ({ page }) => {
  await openChip(page);
  await page.getByRole("button", { name: "Edit schedule" }).click();
  const isEnabled = page.getByRole("switch", { name: "Enabled" });
  if (!(await isEnabled.isChecked())) await isEnabled.click();
  await page.getByLabel("Start").fill("2999-01-29T09:00");
  await page.getByLabel("Interval in hours").fill("48");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("row", { name: /^Full All 48 h In/ })).toBeVisible();

  await page.getByRole("button", { name: "Run Full" }).click();
  await confirm(page, "Run");
  const progress = page.getByRole("progressbar");
  await expect(progress).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText(/^Step \d+ of \d+ · /)).toBeVisible();
  const step = page.getByRole("button", { name: /^Resonator spectroscopy / });
  await step.first().click();
  const card = page.getByRole("region", { name: "Step" });
  await expect(card.getByRole("group", { name: "Qubit" })).toBeVisible({
    timeout: 60_000,
  });
  await expect(card.getByRole("img", { name: /^Resonator spectroscopy of / })).toBeVisible();
  await page.getByRole("button", { name: "Cancel Full" }).first().click();
  await confirm(page, "Cancel calibration");
  await expect(
    page.getByRole("row", { name: /^Full.*cancelled/ }).first(),
  ).toBeVisible({ timeout: 60_000 });
  await expect(progress).toBeHidden();
});

test("makes a project, gives it time and deletes it", async ({ page }) => {
  await logIn(page, "lise@example.com");
  await page.context().clearCookies();
  await logIn(page, ADMINISTRATOR);
  await page.goto("/admin/projects");
  await page.getByRole("button", { name: "New project" }).click();
  await page.getByLabel("Name", { exact: true }).fill("Neutrons");
  await page.getByLabel("Owner", { exact: true }).fill("lise");
  await page.getByRole("option", { name: "lise@example.com" }).click();
  await page.getByLabel("Time in minutes").fill("60");
  await page.getByRole("button", { name: "Create" }).click();
  await page.getByRole("button", { name: "Neutrons" }).click();

  await page.getByRole("button", { name: "Add time" }).click();
  await page.getByLabel("Amount in minutes").fill("30");
  await page.getByRole("button", { name: "Add", exact: true }).first().click();
  await expect(page.getByRole("dialog").getByText("1.5 h")).toBeVisible();
  await page.getByRole("button", { name: "Delete project" }).click();
  await confirm(page, "Delete");
  await expect(page.getByRole("button", { name: "Neutrons" })).toBeHidden();
});

test("disables a user, who is signed out, and deletes them", async ({
  page,
  browser,
}) => {
  const theirs = await (await browser.newContext()).newPage();
  await logIn(theirs, "otto@example.com");
  await logIn(page, ADMINISTRATOR);
  await page.goto("/admin/users");
  await page.getByRole("button", { name: "otto@example.com" }).click();

  await page.getByRole("button", { name: "Disable" }).click();
  await confirm(page, "Disable");
  await expect(page.getByRole("button", { name: "Enable" })).toBeVisible();
  await theirs.goto("/tokens");
  await expect(theirs).toHaveURL(/\/login/);

  await page.getByRole("button", { name: "Delete" }).click();
  await confirm(page, "Delete");
  await expect(page.getByRole("button", { name: "otto@example.com" })).toBeHidden();
  await theirs.context().close();
});

test("publishes an announcement, which others see at once, and deletes it", async ({
  page,
  browser,
}) => {
  const theirs = await (await browser.newContext()).newPage();
  await logIn(theirs, "emmy@example.com");
  await logIn(page, ADMINISTRATOR);
  await page.goto("/admin/announcements");
  await page.getByRole("button", { name: "New announcement" }).click();
  await page.getByLabel("Title").fill("Workshop on pulses");
  await page.getByLabel("Message").fill("On Friday");
  await page.getByRole("button", { name: "Publish" }).click();
  await expect(theirs.getByRole("status").getByText("On Friday")).toBeVisible();

  await page.getByRole("button", { name: "Workshop on pulses" }).click();
  await page.getByRole("button", { name: "Delete" }).click();
  await confirm(page, "Delete");
  await expect(theirs.getByText("On Friday")).toBeHidden();
  await theirs.context().close();
});

test("shows none of it to others", async ({ page }) => {
  await logIn(page, "hedy@example.com");
  await expect(page.getByText("Administration")).toBeHidden();

  await page.goto("/admin/users");

  await expect(page.getByRole("alert")).toContainText(
    "Only administrators can view this page",
    { ignoreCase: true },
  );
});

async function openChip(page: Page) {
  await logIn(page, ADMINISTRATOR);
  await page.getByRole("link", { name: "Chips", exact: true }).last().click();
  await expect(page).toHaveURL("/admin/chips");
  await page.getByRole("link", { name: "sim_2q" }).click();
}

/** Says yes to the question that is open. */
async function confirm(page: Page, button: string) {
  const dialog = page.getByRole("dialog", { name: /\?$/ });
  await dialog.getByRole("button", { name: button }).click();
  await expect(dialog).toBeHidden();
}
