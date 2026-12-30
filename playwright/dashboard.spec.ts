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


import { type Browser, expect, type Page, test } from "@playwright/test";
import { ADMINISTRATOR, CLOUD_URL } from "./cloud/addresses";
import { logIn } from "./utils/login";

test("chooses a project, which stays after a reload", async ({
  page,
  browser,
}) => {
  await logIn(page, "marie@example.com");
  await createProject(browser, "Chemistry", "marie@example.com");
  const project = page.getByRole("combobox", { name: "Project" });
  await expect(project).toHaveText("marie@example.com");

  await project.click();
  for (const option of await page.getByRole("option").all()) {
    await expect(option).toBeInViewport({ ratio: 1 });
  }
  await page.keyboard.press("Home");
  await expect(page.getByRole("option", { name: "Chemistry" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(project).toHaveText("Chemistry");
  await expect(page.getByText("2.0 h")).toBeVisible();

  await page.reload();
  await expect(project).toHaveText("Chemistry");
});

test("stays dark after a reload", async ({ page }) => {
  await logIn(page, "vera@example.com");
  await page.getByRole("button", { name: "Use dark colours" }).click();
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

test("says why an answer failed, and tries again", async ({ page }) => {
  await logIn(page, "rosalind@example.com");
  await page.route("/api/v1/projects?*", (route) =>
    route.fulfill({ status: 500, json: { detail: "the disk is full" } }),
  );
  await page.reload();
  await expect(page.getByRole("alert")).toContainText("the disk is full");

  await page.unroute("/api/v1/projects?*");
  await page.getByRole("button", { name: "Try again" }).click();

  await expect(page.getByRole("combobox", { name: "Project" })).toBeVisible();
});

test("has a menu on a small screen", async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 700 });
  await logIn(page, "chien-shiung@example.com");

  await page.getByRole("button", { name: "Menu" }).click();
  await expect(page.getByRole("dialog").getByText("Chip time left")).toBeVisible();
  await page.getByRole("dialog").getByRole("link", { name: "Home" }).click();

  await expect(page.getByRole("dialog")).toBeHidden();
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
  await page.getByRole("button", { name: "Make the menu narrow" }).click();
  await page.getByRole("button", { name: /Chip time left/ }).hover();
  await expect(page.getByRole("tooltip")).toBeVisible();

  expect(errors).toEqual([]);
});

/** Has the administrator make a project with two hours for its owner. */
async function createProject(browser: Browser, name: string, owner: string) {
  const context = await browser.newContext();
  await logIn(await context.newPage(), ADMINISTRATOR);
  const response = await context.request.post("/api/v1/projects", {
    headers: { Origin: CLOUD_URL },
    data: { name, owner_email: owner, qpu_seconds: 7200 },
  });
  expect(response.status(), await response.text()).toBe(201);
  await context.close();
}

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
