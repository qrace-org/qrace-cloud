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

import { expect, type Locator, type Page, test } from "@playwright/test";
import { DateTime } from "luxon";
import { ADMINISTRATOR, CLOUD_URL, CONTROL_URL } from "./cloud/addresses";
import { approve } from "./utils/approve";
import { logIn } from "./utils/login";

const BADGE = "Digital twin";
const BOOKINGS = "/api/v1/devices/sim_2q/bookings";
const headers = { Origin: CLOUD_URL };
// a job is compiled and simulated, which takes seconds
const RUN_TIMEOUT = 60_000;

test("marks a digital twin wherever its name is", async ({ page }) => {
  test.setTimeout(4 * RUN_TIMEOUT);
  await logIn(page, ADMINISTRATOR);
  await restartRunner(page, "start-twin");
  let booking = "";
  try {
    await page.goto("/chips");
    const main = page.getByRole("main");
    await expectBadge(main.getByRole("link", { name: /sim_2q/ }));
    for (const address of [
      "/chips/sim_2q",
      "/chips/sim_2q/bookings",
      "/admin/chips/sim_2q",
    ]) {
      await page.goto(address);
      await expectBadge(main);
    }
    await page.goto("/admin/chips");
    await expectBadge(page.getByRole("row", { name: /^sim_2q/ }));
    await checkCalibration(page);
    await checkRequest(page);
    await checkUser(page);

    booking = await book(page);
    await page.goto("/");
    await expectBadge(main.getByRole("listitem").filter({ hasText: "sim_2q" }));
    await expectBadge(page.getByRole("row", { name: /^sim_2q/ }));
    await checkJob(page);
  } finally {
    await page.request.delete(`${BOOKINGS}/${booking}`, { headers });
    await restartRunner(page, "start-runner");
  }

  // the job has still run on a twin
  await page.goto("/chips");
  await expect(page.getByText("Simulator")).toBeVisible();
  await page.goto("/");
  await expectBadge(page.getByRole("row", { name: /^bell/ }).first());
});

async function restartRunner(page: Page, order: "start-twin" | "start-runner") {
  await page.request.post(`${CONTROL_URL}/stop-runner`);
  await page.request.post(`${CONTROL_URL}/${order}`, { timeout: RUN_TIMEOUT });
}

async function expectBadge(place: Locator) {
  await expect(place.getByText(BADGE, { exact: true })).toBeVisible();
}

/** Looks at a calibration that is under way, which has plots, in both places that show it. */
async function checkCalibration(page: Page) {
  await page.goto("/admin/chips/sim_2q");
  await page.getByRole("button", { name: "Run Full" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Run" }).click();
  const row = page.getByRole("row", { name: /^Full.*executing/ });
  await row.getByRole("link").click({ timeout: RUN_TIMEOUT });
  await expect(page).toHaveURL(/\/calibrations\//);
  await expectBadge(page.getByRole("main"));

  await page.goto("/run");
  await page.getByRole("tab", { name: "Calibration" }).click();
  await expectBadge(page.getByRole("tabpanel", { name: "Calibration" }));
  await page.getByRole("button", { name: "Cancel Full" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Cancel calibration" }).click();
  await expect(page.getByRole("button", { name: "Cancel Full" })).toBeHidden({
    timeout: RUN_TIMEOUT,
  });
}

/** Asks to calibrate the twin, and approves it. */
async function checkRequest(page: Page) {
  await page.goto("/requests?new=calibration");
  await page.getByRole("combobox", { name: "Chip" }).click();
  const option = page.getByRole("option", { name: "sim_2q" });
  await expectBadge(option);
  await option.click();
  await expectBadge(page.getByRole("combobox", { name: "Chip" }));
  await page.getByLabel("Reason").fill("To try it first.");
  await page.getByRole("button", { name: "Submit" }).click();
  const row = page.getByRole("row", { name: /^Calibration access for sim_2q/ }).first();
  await expectBadge(row);
  await page.goto("/approvals");
  await expectBadge(row);
  await row.click();
  await expectBadge(page.getByRole("dialog"));
  await approve(page);
  await expect(page.getByRole("dialog").getByRole("status")).toHaveText("approved");
}

async function checkUser(page: Page) {
  await page.goto("/admin/users");
  await page.getByRole("row", { name: ADMINISTRATOR }).click();
  const panel = page.getByRole("dialog");
  await expectBadge(panel);
  await panel.getByRole("switch", { name: "Calibration access to sim_2q" }).click();
  await page.getByRole("button", { name: "Remove", exact: true }).click();
}

async function book(page: Page): Promise<string> {
  const start = DateTime.now().startOf("week").plus({ weeks: 1, days: 5, hours: 9 });
  const data = {
    starts_at: start.toUTC().toISO(),
    ends_at: start.plus({ hours: 1 }).toUTC().toISO(),
  };
  const response = await page.request.post(BOOKINGS, { headers, data });
  expect(response.status(), await response.text()).toBe(201);
  return (await response.json()).id;
}

/** Runs the example on the twin, and looks at the chip that is chosen, the job and the list of jobs. */
async function checkJob(page: Page) {
  await page.goto("/run");
  await expectBadge(page.getByRole("combobox", { name: "Chip" }));
  await page.getByRole("button", { name: "Example" }).click();
  await page.getByRole("button", { name: "Run", exact: true }).click();
  const results = page.getByRole("tabpanel", { name: "Results" });
  await expect(results.getByText("Successful")).toBeVisible({ timeout: RUN_TIMEOUT });
  await expectBadge(results);
  await page.getByRole("tab", { name: "Jobs" }).click();
  await expectBadge(page.getByRole("row", { name: /^bell/ }).first());
}
