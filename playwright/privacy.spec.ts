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

test("shows without a sign-in who runs the cloud, and how long it keeps things", async ({
  page,
}) => {
  await page.goto("/login");
  await page.getByRole("link", { name: "Privacy" }).click();

  await expect(page).toHaveURL("/privacy");
  await expect(page.getByText("The Test Laboratory")).toBeVisible();
  await expect(page.getByRole("link", { name: "privacy@example.com" })).toBeVisible();
  await expect(page.getByText("Until deleted").first()).toBeVisible();
});
