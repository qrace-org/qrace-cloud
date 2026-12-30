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

test("gives the focus back when a panel closes", async ({ page }) => {
  await logIn(page, "hertha@example.com");
  await page.goto("/projects");
  const name = page.getByRole("button", { name: "hertha@example.com" });
  await name.focus();
  await page.keyboard.press("Space");
  await closePanel(page);
  await expect(name).toBeFocused();

  await page.goto("/requests");
  const start = page.getByRole("link", { name: "New request" });
  await start.focus();
  await page.keyboard.press("Enter");
  await closePanel(page);
  await expect(start).toBeFocused();
});

test("gives the focus to the list when what opened a panel is gone", async ({
  page,
}) => {
  await logIn(page, "cecilia@example.com");
  await page.goto("/projects");
  const start = page.getByRole("link", { name: "New project" });
  await start.focus();
  await page.keyboard.press("Enter");
  await closePanel(page);
  await expect(page).toHaveURL("/requests");
  await expect(page.locator("[data-list]")).toBeFocused();

  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Request" })).toBeFocused();
});

/** Closes the panel at the side with the keyboard, once it is open. */
async function closePanel(page: Page) {
  const panel = page.getByRole("dialog");
  await expect(panel).toBeVisible();
  // a press while the panel still opens is missed
  await expect(async () => {
    await page.keyboard.press("Escape");
    await expect(panel).toHaveCount(0, { timeout: 1000 });
  }).toPass();
}
