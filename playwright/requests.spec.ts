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

test("asks for more time, and hears that it is granted", async ({ page, browser }) => {
  await logIn(page, "mae@example.com");
  await page.getByRole("link", { name: "Ask for more" }).click();
  await expect(page.getByLabel("What do you need?")).toHaveText("More chip time");
  await expect(page.getByLabel("Project", { exact: true }).last()).toHaveText("mae@example.com");

  await page.getByLabel("Minutes on the chips").fill("120");
  await expect(page.getByText("That is 2.0 h.")).toBeVisible();
  await page.getByLabel("Why?").fill("The course begins on Monday.");
  await page.getByRole("button", { name: "Send request" }).click();

  const request = page.getByRole("row", { name: "2.0 h more for mae@example.com" });
  await expect(request).toContainText("pending");
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await decide(browser, "mae@example.com", { is_granted: true, answer: "Good luck!" });

  await expect(request).toContainText("granted");
  await expect(page.getByRole("complementary").getByText("2.0 h")).toBeVisible();
  await request.click();
  await expect(page.getByText("The course begins on Monday.")).toBeVisible();
  await expect(page.getByText("Good luck!")).toBeVisible();
  await expect(page.getByRole("button", { name: "Take back" })).toHaveCount(0);
});

test("asks for a project, not for the same twice, and takes it back", async ({ page }) => {
  await logIn(page, "stephanie@example.com");
  await page.goto("/projects");
  await askForProject(page);
  await page.goto("/projects");
  await askForProject(page);
  await expect(page.getByRole("alert")).toHaveText("you have asked for that already");
  await page.getByRole("button", { name: "Close" }).click();

  await page.getByRole("row", { name: "New project Kevlar" }).click();
  await page.getByRole("button", { name: "Take back" }).click();

  await expect(page.getByRole("dialog").getByText("withdrawn")).toBeVisible();
});

test("asks for pulses of your own in a project", async ({ page }) => {
  await logIn(page, "donna@example.com");
  await page.goto("/projects");
  await page.getByRole("row", { name: "donna@example.com" }).click();
  await page.getByRole("link", { name: "Ask for your own pulses" }).click();
  await page.getByLabel("Why?").fill("I shape them by hand.");

  await page.getByRole("button", { name: "Send request" }).click();

  await expect(page.getByRole("row", { name: "Your own pulses in donna@example.com" })).toBeVisible();
});

/** Fills in the form for a new project, from the page of the projects. */
async function askForProject(page: Page) {
  await page.getByRole("link", { name: "New project" }).click();
  await page.getByLabel("Name").fill("Kevlar");
  await page.getByLabel("Why?").fill("It needs its own time.");
  await page.getByRole("button", { name: "Send request" }).click();
}

/** Has the administrator decide on what somebody asked for. */
async function decide(browser: Browser, email: string, decision: object) {
  const context = await browser.newContext();
  await logIn(await context.newPage(), ADMINISTRATOR);
  const requests = await context.request.get("/api/v1/requests?to_decide=true&status=pending");
  const { data } = await requests.json();
  const { id } = data.find((request: { email: string }) => request.email === email);
  const response = await context.request.post(`/api/v1/requests/${id}/decision`, {
    headers: { Origin: CLOUD_URL },
    data: decision,
  });
  expect(response.ok()).toBe(true);
  await context.close();
}
