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
import { approve } from "./utils/approve";
import { logIn } from "./utils/login";
import { createProject } from "./utils/projects";

test("a project goes from its owner to somebody else", async ({
  page: owner,
  browser,
}) => {
  const other = await openProjects(browser, "irene@example.com");
  await logIn(owner, "lisa@example.com");
  await createProject(browser, "Superconductors", "lisa@example.com");
  await openProject(owner, "Superconductors");

  await owner.getByRole("button", { name: "Add member" }).click();
  await owner.getByRole("textbox", { name: "Email" }).fill("irene@example.com");
  await owner.getByRole("button", { name: "Add", exact: true }).click();

  const member = owner.getByRole("listitem").filter({ hasText: "irene@example.com" });
  await expect(member).toBeVisible();
  // she sees it without a reload
  const row = other.getByRole("row", { name: "Superconductors" });
  await expect(row).toContainText("Member");
  await row.click();
  await expect(other.getByRole("button", { name: "Add member" })).toHaveCount(0);
  await expect(other.getByRole("button", { name: "Leave project" })).toBeVisible();

  await member.getByRole("button", { name: "More" }).click();
  await owner.getByRole("menuitem", { name: "Transfer" }).click();
  await owner.getByRole("button", { name: "Cancel" }).click();
  await expect(member.getByRole("button", { name: "More" })).toBeFocused();
  await member.getByRole("button", { name: "More" }).click();
  await owner.getByRole("menuitem", { name: "Transfer" }).click();
  await expect(owner.getByText(/only they or an administrator can transfer it back/)).toBeVisible();
  await owner.getByRole("button", { name: "Transfer" }).click();

  await expect(member).toContainText("Owner");
  await expect(other.getByRole("button", { name: "Add member" })).toBeVisible();

  await owner.getByRole("button", { name: "Leave project" }).click();
  await expect(owner.getByText("Your tokens for this project stop working.")).toBeVisible();
  await owner.getByRole("button", { name: "Leave", exact: true }).click();

  await expect(owner.getByRole("dialog")).toHaveCount(0);
  await expect(owner.getByRole("row", { name: "Superconductors" })).toHaveCount(0);
  await other.context().close();
});

test("somebody joins a project with a link, and is taken out of it", async ({
  page: owner,
  browser,
}) => {
  const context = await browser.newContext();
  const other = await context.newPage();
  await logIn(other, "rita@example.com");
  await context.clearCookies();
  await logIn(owner, "gerty@example.com");
  await createProject(browser, "Error correction", "gerty@example.com");
  await openProject(owner, "Error correction");
  const link = await owner.getByText(/\/join\//).innerText();

  await other.goto(link);
  await other.getByRole("link", { name: "Continue with Test" }).click();
  await other.getByLabel("Email").fill("rita@example.com");
  await other.getByRole("button", { name: "Sign in" }).click();
  await expect(other.getByRole("textbox", { name: "Project" })).toHaveValue("Error correction");
  await other.getByLabel("Reason").fill("We measure the same chip.");
  await other.getByRole("button", { name: "Submit" }).click();
  const request = other.getByRole("row", { name: "Project access for Error correction" });
  await expect(request).toContainText("pending");

  await owner.goto("/approvals");
  await owner.getByRole("row", { name: "rita@example.com" }).click();
  await approve(owner);

  await expect(request).toContainText("approved");
  await other.getByRole("combobox", { name: "Project" }).click();
  await expect(other.getByRole("option", { name: "Error correction" })).toBeVisible();

  const member = owner.getByRole("listitem").filter({ hasText: "rita@example.com" });
  await openProject(owner, "Error correction");
  await member.getByRole("button", { name: "More" }).click();
  await owner.getByRole("menuitem", { name: "Remove" }).click();
  await expect(owner.getByText("Their tokens for this project stop working.")).toBeVisible();
  await owner.getByRole("dialog").last().getByRole("button", { name: "Remove" }).click();

  await expect(member).toHaveCount(0);
  await expect(other.getByRole("option", { name: "Error correction" })).toHaveCount(0);
  await context.close();
});

test("says why somebody cannot be added, and deletes a project", async ({
  page,
  browser,
}) => {
  await logIn(page, "tu.youyou@example.com");
  await createProject(browser, "Short lived", "tu.youyou@example.com");
  await openProject(page, "Short lived");
  await page.getByRole("button", { name: "Add member" }).click();
  await page.getByRole("textbox", { name: "Email" }).fill("nobody@example.com");
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("alert")).toHaveText("there is no user");

  await page.getByRole("button", { name: "Delete project" }).click();
  await page.getByRole("button", { name: "Delete", exact: true }).click();

  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("row", { name: "Short lived" })).toHaveCount(0);
});

/** Signs somebody in in a browser of their own, and shows their projects, which it keeps up to date. */
async function openProjects(browser: Browser, email: string): Promise<Page> {
  const context = await browser.newContext();
  const page = await context.newPage();
  await logIn(page, email);
  const isListening = page.waitForResponse("/api/v1/events");
  await page.goto("/projects");
  await isListening;
  return page;
}

/** Opens the panel of a project. */
async function openProject(page: Page, name: string) {
  await page.goto("/projects");
  await page.getByRole("row", { name }).click();
}
