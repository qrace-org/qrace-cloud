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

import { expect, test } from "@playwright/test";

test("shows the version of the cloud", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });

  await page.goto("/");

  const health = await page.request.get("/api/v1/health");
  const { version } = await health.json();
  await expect(page.getByText(`Version ${version}`)).toBeVisible();
  expect(errors).toEqual([]);
});

test("signs in and comes back as who one is", async ({ page }) => {
  await page.goto("/api/v1/auth/test/login");
  await page.getByLabel("Email").fill("grace@example.com");
  await page.getByRole("button", { name: "Sign in" }).click();

  await expect(page).toHaveURL("/");
  const me = await page.request.get("/api/v1/me");
  expect(await me.json()).toMatchObject({
    email: "grace@example.com",
    is_admin: false,
  });
});
