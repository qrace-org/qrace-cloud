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
import { CLOUD_URL } from "./cloud/addresses";
import { logIn } from "./utils/login";

test("makes a token, which works and is shown this once", async ({
  page,
  context,
  playwright,
}) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await logIn(page, "dorothy@example.com");
  await page.getByRole("link", { name: "Tokens" }).click();
  await expect(page.getByText("You have no tokens yet.")).toBeVisible();

  const panel = await makeToken(page, "My laptop");
  await expect(panel.getByText("It cannot be shown again.")).toBeVisible();
  await panel.getByRole("button", { name: "Copy: Your token" }).click();
  const secret = await page.evaluate(() => navigator.clipboard.readText());
  await expect(panel.getByText(secret)).toHaveCount(2);
  await expect(panel.getByText(`"${CLOUD_URL}/api/v1"`)).toBeVisible();
  await panel.getByRole("button", { name: "I have copied it" }).click();

  const row = page.getByRole("row", { name: "My laptop" });
  await expect(row).toContainText("dorothy@example.com");
  await expect(row).toContainText("valid");
  await expect(page.getByText(secret)).toHaveCount(0);

  const program = await playwright.request.newContext({
    baseURL: CLOUD_URL,
    extraHTTPHeaders: { Authorization: `Bearer ${secret}` },
  });
  expect((await program.get("/api/v1/devices")).status()).toBe(200);

  await row.click();
  await page.getByRole("button", { name: "Delete" }).click();
  const question = page.getByRole("dialog", { name: /^Delete the token/ });
  await expect(question).toContainText("refused from then on");
  await question.getByRole("button", { name: "Delete" }).click();

  await expect(page.getByText("You have no tokens yet.")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect((await program.get("/api/v1/devices")).status()).toBe(401);
  await program.dispose();
});

test("does not lose a new token that was not copied", async ({ page }) => {
  await logIn(page, "maria@example.com");
  await page.getByRole("link", { name: "Tokens" }).click();
  const panel = await makeToken(page, "Not copied");
  const question = page.getByRole("dialog", { name: "Close without your token?" });

  await page.mouse.click(300, 300);
  await expect(question).toHaveCount(0);

  await expect(async () => {
    await page.keyboard.press("Escape");
    await expect(question).toBeVisible({ timeout: 1000 });
  }).toPass();
  await question.getByRole("button", { name: "Cancel" }).click();
  await expect(question).toHaveCount(0);

  await page.goBack();
  await question.getByRole("button", { name: "Cancel" }).click();
  await expect(panel.getByText("It cannot be shown again.")).toBeVisible();
  await expect(page).toHaveURL("/tokens");

  await page.goBack();
  await question.getByRole("button", { name: "Close" }).first().click();
  await expect(page).toHaveURL("/");
});

test("says how long a token may be valid", async ({ page }) => {
  await logIn(page, "ada.y@example.com");
  await page.goto("/tokens");
  await page.getByRole("button", { name: "New token" }).click();
  await page.getByLabel("What is it for?").fill("For ever");
  await page.getByLabel("Days that it is valid").fill("4000");

  await page.getByRole("button", { name: "Make token" }).click();

  await expect(page.getByRole("alert")).toHaveText("a token lives from 1 to 365 days");
});

/** Makes a token for the current project, and gives the panel that shows it. */
async function makeToken(page: Page, title: string) {
  await page.getByRole("button", { name: "New token" }).click();
  await page.getByLabel("What is it for?").fill(title);
  await page.getByRole("button", { name: "Make token" }).click();
  const panel = page.getByRole("dialog", { name: "Copy your token now" });
  await expect(panel).toBeVisible();
  return panel;
}
