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
import { logIn } from "./utils/login";

test("sends one to the sign-in, and back to the page one came for", async ({
  page,
}) => {
  await page.goto("/chips?tab=mine");
  await expect(page).toHaveURL("/login?return_to=%2Fchips%3Ftab%3Dmine");

  await page.getByRole("link", { name: "Continue with Test" }).click();
  await page.getByLabel("Email").fill("lise@example.com");
  await page.getByRole("button", { name: "Sign in" }).click();

  await expect(page).toHaveURL("/chips?tab=mine");
  await page.getByRole("button", { name: "Account" }).click();
  await expect(page.getByText("lise@example.com").last()).toBeVisible();
});

test("says why a sign-in failed", async ({ page }) => {
  await page.goto("/api/v1/auth/test/callback?code=old&state=old");

  await expect(page).toHaveURL("/login?error=expired");
  await expect(page.getByRole("alert")).toHaveText("Sign-in expired");
});

test("signs out", async ({ page }) => {
  await logIn(page, "emmy@example.com");

  await page.getByRole("button", { name: "Account" }).click();
  await page.getByRole("menuitem", { name: "Sign out" }).click();

  await expect(page).toHaveURL("/login");
  expect((await page.request.get("/api/v1/me")).status()).toBe(401);
  await page.goto("/");
  await expect(page).toHaveURL("/login?return_to=%2F");
});
