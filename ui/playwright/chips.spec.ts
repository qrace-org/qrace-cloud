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


import { expect, type Page, test } from "@playwright/test";
import { ADMINISTRATOR, CLOUD_URL, CONTROL_URL } from "./cloud/addresses";
import { logIn } from "./utils/login";

test("lists the chips, and opens one", async ({ page }) => {
  await logIn(page, "barbara@example.com");
  await page.getByRole("link", { name: "Chips", exact: true }).click();

  const chip = page.getByRole("link", { name: "sim_2q" });
  await expect(chip).toContainText("online");
  await expect(chip).toContainText("2 qubits");
  await expect(chip).toContainText("Simulator");

  await chip.click();
  await expect(page).toHaveURL("/chips/sim_2q");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("sim_2q");
  await expect(page.getByText("No bookings")).toBeVisible();
});

test("shows the parameters of a chip on a drawing, on a chart and in a table", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await logIn(page, "mary@example.com");
  await page.goto("/chips/sim_2q");
  await expect(page.getByText(/Calibrated (just now|.* ago)/)).toBeVisible();

  await page.getByRole("img", { name: "Qubit 0" }).hover();
  await expect(page.getByRole("tooltip")).toContainText(/Frequency: [\d.]+ GHz/);
  await page.getByRole("img", { name: "Qubit 1" }).focus();
  await expect(page.getByRole("tooltip").filter({ hasText: "Qubit 1 (q13)" })).toBeAttached();

  await page.getByRole("tab", { name: "Chart" }).click();
  await expect(page.getByRole("img", { name: /Qubit 1: [\d.]+ GHz/ })).toBeVisible();

  await page.getByRole("tab", { name: "Table" }).click();
  await expect(page.getByRole("button", { name: "Frequency (GHz)" })).toBeVisible();
  await expect(page.getByRole("row", { name: "q13" })).toContainText(/\d\.\d+/);
  expect(errors).toEqual([]);
});

test("shows that a chip goes offline and comes back while one looks at it", async ({
  page,
}) => {
  await openChip(page, "annie@example.com");
  await expect(page.getByRole("main").getByText("online")).toBeVisible();

  try {
    await page.request.post(`${CONTROL_URL}/stop-runner`);

    await expect(page.getByRole("main").getByText("offline", { exact: true })).toBeVisible();
    await expect(page.getByText("Last online")).toBeVisible();
  } finally {
    await page.request.post(`${CONTROL_URL}/start-runner`);
  }
  await expect(page.getByRole("main").getByText("online", { exact: true })).toBeVisible();
});

test("shows that a chip is disabled", async ({ page, browser }) => {
  await openChip(page, "jean@example.com");
  const admin = await browser.newContext();
  await logIn(await admin.newPage(), ADMINISTRATOR);
  const setSwitch = (is_on: boolean) =>
    admin.request.put("/api/v1/devices/sim_2q/switch", {
      headers: { Origin: CLOUD_URL },
      data: { is_on },
    });

  try {
    expect((await setSwitch(false)).ok()).toBe(true);
    await expect(page.getByText("disabled")).toBeVisible();
  } finally {
    await setSwitch(true);
    await admin.close();
  }
  await expect(page.getByRole("main").getByText("online", { exact: true })).toBeVisible();
});

/** Opens the page of the simulated chip, and waits until it hears of changes. */
async function openChip(page: Page, email: string) {
  await logIn(page, email);
  const isListening = page.waitForResponse("/api/v1/events");
  await page.goto("/chips/sim_2q");
  await isListening;
}
