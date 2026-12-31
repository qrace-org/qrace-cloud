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

const headers = { Origin: CLOUD_URL };

test("hears that somebody asks to join, and goes to where one decides", async ({
  page: owner,
  browser,
}) => {
  await logIn(owner, "kathleen@example.com");
  const project_id = await createProject(browser, "Diffraction", "kathleen@example.com");
  await openHome(owner);
  const other = await openHomeOf(browser, "maria.g@example.com");

  await other.request.post("/api/v1/requests", {
    headers,
    data: { wish: { kind: "membership", project_id }, reason: "We share a chip." },
  });

  // without a reload
  await owner.getByRole("button", { name: /^Notifications, \d unread/ }).click();
  await owner.getByRole("link", { name: /access request for Diffraction/ }).click();
  await expect(owner).toHaveURL("/approvals");
  await owner.getByRole("row", { name: "maria.g@example.com" }).click();
  await approve(owner);
  await expect(owner.getByRole("dialog").getByRole("status")).toHaveText("approved");

  await other.getByRole("button", { name: /^Notifications, \d unread/ }).click();
  await expect(other.getByRole("link", { name: /access request for Diffraction approved/ })).toBeVisible();
  await other.getByRole("button", { name: "Mark all as read" }).click();
  await expect(other.getByRole("button", { name: "Notifications", exact: true })).toBeVisible();
  await expect(other.getByRole("link", { name: /access request for Diffraction approved/ })).toBeVisible();
  await other.context().close();
});

test("shows what is announced to everyone until one closes it", async ({
  page,
  browser,
}) => {
  await logIn(page, "wu@example.com");
  await openHome(page);
  const admin = await openHomeOf(browser, ADMINISTRATOR);
  const response = await admin.request.post("/api/v1/notices", {
    headers,
    data: {
      title: "Maintenance",
      body: "No jobs on Friday.\n".repeat(30),
      severity: "warning",
    },
  });
  const { id } = await response.json();

  try {
    const line = page.getByRole("region", { name: "Announcement" });
    await expect(line).toContainText("Maintenance");
    await expect(line.getByRole("status")).toContainText("No jobs on Friday.");
    expect((await line.boundingBox())!.height).toBeLessThan(130);
    await line.getByRole("button", { name: "Close announcement" }).click();
    await expect(line).toHaveCount(0);

    await page.reload();
    await expect(page.getByRole("button", { name: "Notifications", exact: true })).toBeVisible();
    await expect(line).toHaveCount(0);
  } finally {
    await admin.request.delete(`/api/v1/notices/${id}`, { headers });
    await admin.context().close();
  }
});

/** Shows the first page, once it hears what changes. */
async function openHome(page: Page) {
  const isListening = page.waitForResponse("/api/v1/events");
  await page.goto("/");
  await isListening;
}

async function openHomeOf(browser: Browser, email: string): Promise<Page> {
  const page = await (await browser.newContext()).newPage();
  await logIn(page, email);
  await openHome(page);
  return page;
}
