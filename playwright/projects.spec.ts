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
import { CLOUD_URL } from "./cloud/addresses";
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

  await owner.getByRole("button", { name: "Add a member" }).click();
  await owner.getByLabel("Their email").fill("irene@example.com");
  await owner.getByRole("button", { name: "Add", exact: true }).click();

  const member = owner.getByRole("listitem").filter({ hasText: "irene@example.com" });
  await expect(member).toBeVisible();
  // she sees it without a reload
  const row = other.getByRole("row", { name: "Superconductors" });
  await expect(row).toContainText("Member");
  await row.click();
  await expect(other.getByRole("button", { name: "Add a member" })).toHaveCount(0);
  await expect(other.getByRole("button", { name: "Leave project" })).toBeVisible();

  await member.getByRole("button", { name: "Make owner" }).click();
  await expect(owner.getByText("They decide on its members from then on")).toBeVisible();
  await owner.getByRole("button", { name: "Give" }).click();

  await expect(member).toContainText("Owner");
  await expect(other.getByRole("button", { name: "Add a member" })).toBeVisible();

  await owner.getByRole("button", { name: "Leave project" }).click();
  await expect(owner.getByText("Your tokens for it end at once")).toBeVisible();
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
  const link = await owner.getByText(/requests\?new=membership/).innerText();

  await other.goto(link);
  await other.getByRole("link", { name: "Continue with Test" }).click();
  await other.getByLabel("Email").fill("rita@example.com");
  await other.getByRole("button", { name: "Sign in" }).click();
  await other.getByLabel("Why?").fill("We measure the same chip.");
  await other.getByRole("button", { name: "Send request" }).click();
  const request = other.getByRole("row", { name: "A place in Error correction" });
  await expect(request).toContainText("pending");

  await grantOnlyRequest(owner);

  await expect(request).toContainText("granted");
  await other.getByRole("combobox", { name: "Project" }).click();
  await expect(other.getByRole("option", { name: "Error correction" })).toBeVisible();

  const member = owner.getByRole("listitem").filter({ hasText: "rita@example.com" });
  await owner.reload();
  await owner.getByRole("row", { name: "Error correction" }).click();
  await member.getByRole("button", { name: "Remove" }).click();
  await expect(owner.getByText("their tokens for it end at once")).toBeVisible();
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
  await page.getByRole("button", { name: "Add a member" }).click();
  await page.getByLabel("Their email").fill("nobody@example.com");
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

/** Grants the one request that waits for the owner of a project. */
async function grantOnlyRequest(owner: Page) {
  const requests = await owner.request.get(
    "/api/v1/requests?to_decide=true&status=pending",
  );
  const { data } = await requests.json();
  expect(data).toHaveLength(1);
  const decision = await owner.request.post(`/api/v1/requests/${data[0].id}/decision`, {
    headers: { Origin: CLOUD_URL },
    data: { is_granted: true },
  });
  expect(decision.ok()).toBe(true);
}
