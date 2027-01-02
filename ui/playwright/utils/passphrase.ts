// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import type { Page } from "@playwright/test";

/** Fills in a new passphrase, twice. */
export async function choosePassphrase(page: Page, passphrase: string) {
  await page.getByRole("textbox", { name: "New passphrase" }).fill(passphrase);
  await page.getByRole("textbox", { name: "Repeat" }).fill(passphrase);
}

/** Sets one's first passphrase in Settings. */
export async function setPassphrase(page: Page, passphrase: string) {
  await page.goto("/settings");
  await page.getByRole("button", { name: "Set passphrase" }).click();
  await choosePassphrase(page, passphrase);
  await page.getByRole("button", { name: "Set", exact: true }).click();
  await page.getByRole("button", { name: "Done" }).click();
}
