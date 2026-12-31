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

test("shows the privacy policy without a sign-in", async ({ page }) => {
  await page.goto("/login");
  await page.getByRole("link", { name: "Privacy policy" }).click();

  await expect(page).toHaveURL("/privacy");
  await expect(page.getByRole("heading", { name: "Privacy policy" })).toBeVisible();
  await expect(page.getByText("The Test Laboratory is responsible")).toBeVisible();
  await expect(page.getByRole("link", { name: "privacy@example.com" }).first()).toBeVisible();
  await expect(page.getByRole("row", { name: "Jobs Until you delete them" })).toBeVisible();
  await expect(page.getByText("The Test Authority")).toBeVisible();
});
