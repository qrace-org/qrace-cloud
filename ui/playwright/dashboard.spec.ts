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
import { createProject } from "./utils/projects";

test("chooses a project, which stays after a reload", async ({
  page,
  browser,
}) => {
  await logIn(page, "marie@example.com");
  await createProject(browser, "Chemistry", "marie@example.com");
  const project = page.getByRole("combobox", { name: "Project" });
  await expect(project).toHaveText("Personal");

  await project.click();
  for (const option of await page.getByRole("option").all()) {
    await expect(option).toBeInViewport({ ratio: 1 });
  }
  await page.keyboard.press("End");
  await expect(page.getByRole("option", { name: "Chemistry" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(project).toHaveText("Chemistry");
  await expect(page.getByText("2 h")).toBeVisible();

  await page.reload();
  await expect(project).toHaveText("Chemistry");
});

test("stays dark after a reload", async ({ page }) => {
  await logIn(page, "vera@example.com");
  await page.getByRole("button", { name: "Dark mode" }).click();
  await expect(page.locator("html")).toHaveClass("dark");

  await page.reload();

  await expect(page.locator("html")).toHaveClass("dark");
});

test("shows what changes in the cloud without a reload", async ({
  page,
  browser,
}) => {
  const isListening = page.waitForResponse("/api/v1/events");
  await logIn(page, "hedy@example.com");
  await isListening;
  await page.getByRole("combobox", { name: "Project" }).click();
  await expect(page.getByRole("option")).toHaveCount(1);

  await createProject(browser, "Radio", "hedy@example.com");

  await expect(page.getByRole("option", { name: "Radio" })).toBeVisible();
});

test("shows chips and one's last job", async ({ page }) => {
  await logIn(page, "chien@example.com");
  await expect(page.getByRole("row", { name: /^sim_2q 2/ })).toBeVisible();
  await expect(page.getByText("No bookings")).toBeVisible();
  await expect(page.getByRole("cell", { name: "No jobs" })).toBeVisible();

  await page.getByRole("main").getByRole("link", { name: "Run" }).click();
  await page.getByRole("button", { name: "Example" }).click();
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expect(page.getByText("Successful").first()).toBeVisible({ timeout: 30_000 });
  await page.getByRole("link", { name: "Dashboard" }).first().click();
  const job = page.getByRole("row", { name: /sim_2q.*successful/i });
  await expect(job).toBeVisible();

  await job.getByRole("link").click();
  await expect(page).toHaveURL(/\/run\?job=/);
});

test("says why an answer failed, and tries again", async ({ page }) => {
  await logIn(page, "rosalind@example.com");
  await page.route("/api/v1/projects?*", (route) =>
    route.fulfill({ status: 500, json: { detail: "the disk is full" } }),
  );
  await page.reload();
  await expect(page.getByRole("alert")).toContainText("the disk is full");

  await page.unroute("/api/v1/projects?*");
  await page.getByRole("button", { name: "Retry" }).click();

  await expect(page.getByRole("combobox", { name: "Project" })).toBeVisible();
});

test("has a menu on a small screen", async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 700 });
  await logIn(page, "chien-shiung@example.com");

  await page.getByRole("button", { name: "Menu" }).click();
  const menu = page.getByRole("dialog", { name: "Menu" });
  await expect(menu.getByRole("link", { name: "Request time" })).toBeVisible();
  await menu.getByRole("link", { name: "Dashboard" }).click();

  await expect(menu).toBeHidden();
});

test("needs nothing that the cloud's policy refuses", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await logIn(page, "katherine@example.com");

  await page.getByRole("combobox", { name: "Project" }).click();
  await expectStill(page);
  await closeOpen(page);
  await page.getByRole("button", { name: "Account" }).click();
  await expectStill(page);
  await closeOpen(page);
  await page.getByRole("button", { name: "Collapse menu" }).click();
  await page.getByRole("link", { name: /^Time left/ }).hover();
  await expect(page.getByRole("tooltip")).toHaveText(/^Time left: /);

  expect(errors).toEqual([]);
});

/** Checks that the page behind an open list or menu does not scroll. */
async function expectStill(page: Page) {
  await expect(page.locator("body")).toHaveCSS("overflow", "hidden");
}

/** Closes the list or menu that is open. */
async function closeOpen(page: Page) {
  // Radix does not hear a key in the first moment after it opens something
  await expect(async () => {
    await page.keyboard.press("Escape");
    await expect(page.locator("body")).not.toHaveCSS("overflow", "hidden", {
      timeout: 500,
    });
  }).toPass();
}
