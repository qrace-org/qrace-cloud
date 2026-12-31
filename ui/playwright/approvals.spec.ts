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
import { approve } from "./utils/approve";
import { logIn } from "./utils/login";
import { createProject } from "./utils/projects";

test("an owner decides who joins, one after the other", async ({ page, browser }) => {
  const first = await logInElsewhere(browser, "wu.first@example.com");
  const second = await logInElsewhere(browser, "wu.second@example.com");
  await logIn(page, "wu.owner@example.com");
  await expect(page.getByRole("link", { name: "Approvals" })).toHaveCount(0);
  const project_id = await createProject(browser, "Parity", "wu.owner@example.com");
  await page.reload();
  const entry = page
    .getByRole("complementary")
    .getByRole("link", { name: "Approvals" });
  await expect(entry).toHaveText("Approvals");

  await ask(first, { kind: "membership", project_id }, "We work together.");
  await expect(entry).toHaveText("Approvals1 pending");
  await ask(second, { kind: "membership", project_id }, "I am curious.");
  await expect(entry).toHaveText("Approvals2 pending");

  await entry.click();
  const panel = page.getByRole("dialog");
  await page.getByRole("row", { name: "wu.first@example.com" }).click();
  await expect(panel.getByText("We work together.")).toBeVisible();
  await approve(page);
  await expect(panel.getByRole("status")).toHaveText("approved");

  await expect(panel.getByRole("button", { name: "Next" })).toBeFocused();
  await panel.getByRole("button", { name: "Next" }).click();
  await expect(panel.getByText("I am curious.")).toBeVisible();
  await expect(panel.getByRole("heading", { name: "Project access request" })).toBeFocused();
  await panel.getByLabel("Comment").fill("Ask again next year.");
  await panel.getByRole("button", { name: "Reject" }).click();
  await panel.getByRole("button", { name: "Close" }).first().click();

  await expect(page.getByText("No requests")).toBeVisible();
  await expect(entry).toHaveText("Approvals");
  await page.getByRole("tab", { name: "Resolved" }).click();
  const row = page.getByRole("row", { name: "wu.second@example.com" });
  await expect(row).toContainText("rejected");
  await row.click();
  await expect(panel.getByText("Ask again next year.")).toBeVisible();
  await expect(panel.getByRole("button", { name: "Approve" })).toHaveCount(0);

  await first.goto("/projects");
  await expect(first.getByRole("row", { name: "Parity" })).toContainText("Member");
  await second.goto("/requests");
  await second.getByRole("row", { name: "Project access for Parity" }).click();
  await expect(second.getByText("Ask again next year.")).toBeVisible();
  await first.context().close();
  await second.context().close();
});

test("an administrator decides on a new project", async ({ page, browser }) => {
  const asker = await logInElsewhere(browser, "sofia@example.com");
  await logIn(page, ADMINISTRATOR);
  await page.getByRole("link", { name: "Approvals" }).click();

  const wish = { kind: "new-project", name: "Spinning tops", qpu_seconds: 3600 };
  await ask(asker, wish, "It needs its own time.");
  await page.getByRole("row", { name: "New project for Spinning tops" }).click();
  await expect(page.getByRole("dialog")).toContainText("Amount1 h");
  await approve(page);
  await expect(page.getByRole("dialog").getByRole("status")).toHaveText("approved");

  await asker.goto("/projects");
  await expect(asker.getByRole("row", { name: "Spinning tops" })).toContainText("Owner");
  await asker.context().close();
});

test("says that somebody was faster", async ({ page, browser }) => {
  const asker = await logInElsewhere(browser, "hypatia@example.com");
  const wish = { kind: "new-project", name: "Cones", qpu_seconds: 60 };
  const id = await ask(asker, wish, "To cut them.");
  await logIn(page, ADMINISTRATOR);
  // or the page could hear of it in time, and say so itself
  await page.route("/api/v1/events", (route) => route.abort());
  await page.goto("/approvals");
  await page.getByRole("row", { name: "New project for Cones" }).click();
  await asker.request.delete(`/api/v1/requests/${id}`, { headers: { Origin: CLOUD_URL } });

  await approve(page);

  const panel = page.getByRole("dialog");
  await expect(panel.getByText("Already cancelled")).toBeVisible();
  await expect(panel.getByRole("button", { name: "Approve" })).toHaveCount(0);
  await asker.context().close();
});

test("says at once that a request was cancelled", async ({ page, browser }) => {
  const asker = await logInElsewhere(browser, "hypatia@example.com");
  const wish = { kind: "new-project", name: "Spheres", qpu_seconds: 60 };
  const id = await ask(asker, wish, "To pack them.");
  await logIn(page, ADMINISTRATOR);
  await page.goto("/approvals");
  await page.getByRole("row", { name: "New project for Spheres" }).click();
  const panel = page.getByRole("dialog");
  await expect(panel.getByRole("button", { name: "Approve" })).toBeVisible();

  await asker.request.delete(`/api/v1/requests/${id}`, { headers: { Origin: CLOUD_URL } });

  await expect(panel.getByText("Already cancelled")).toBeVisible();
  await expect(panel.getByRole("button", { name: "Approve" })).toHaveCount(0);
  await asker.context().close();
});

/** Signs somebody in in a browser of their own. */
async function logInElsewhere(browser: Browser, email: string): Promise<Page> {
  const page = await (await browser.newContext()).newPage();
  await logIn(page, email);
  return page;
}

/** Asks for something as the one who is signed in on a page, and gives the id of the request. */
async function ask(page: Page, wish: object, reason: string): Promise<string> {
  const response = await page.request.post("/api/v1/requests", {
    headers: { Origin: CLOUD_URL },
    data: { wish, reason },
  });
  expect(response.status(), await response.text()).toBe(201);
  return (await response.json()).id;
}
