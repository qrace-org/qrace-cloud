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

import { resolve } from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { DateTime } from "luxon";
import { ADMINISTRATOR, CLOUD_URL } from "../playwright/cloud/addresses";
import { logIn } from "../playwright/utils/login";
import { createProject } from "../playwright/utils/projects";
import { BELL_CIRCUIT } from "../src/lib/qasm/language";
import { Recording } from "./recording";

const FOLDER = resolve(import.meta.dirname, "../../docs/src/pages/pictures");
const USER = "lise@example.com";
const PROJECT = "Chemistry";
const RUN_TIMEOUT = 60_000;
const CALIBRATION_TIMEOUT = 8 * 60_000;

test("a circuit runs", async ({ page, browser }) => {
  test.setTimeout(5 * RUN_TIMEOUT);
  await logIn(page, USER);
  await createProject(browser, PROJECT, USER);
  await chooseProject(page);
  await page.goto("/run");
  await expect(page.getByText("No file open")).toBeVisible();
  const recording = new Recording(page);
  await recording.add(1);
  await recording.click(page.getByRole("button", { name: "Example" }));
  await expect(page.locator(".cm-content")).toContainText("OPENQASM");
  await recording.add(1.5);
  const circuit = page.getByRole("button", { name: "Circuit", exact: true });
  await recording.click(circuit);
  await expect(page.getByRole("region", { name: "Circuit" }).getByRole("img")).toBeVisible();
  await recording.add(2.5);
  await recording.click(circuit);
  await recording.click(page.getByLabel("Shots"));
  await page.getByLabel("Shots").fill("2000");
  await recording.add(0.8);

  await recording.click(page.getByRole("button", { name: "Run" }));

  await expect(page.getByText("Successful")).toBeVisible({
    timeout: RUN_TIMEOUT,
  });
  await expect(page.getByRole("row", { name: /^00 / })).toBeVisible();
  await recording.add(2.5);
  await recording.click(page.getByRole("button", { name: "Move panel right" }));
  await recording.add(1);
  await recording.click(page.getByRole("tab", { name: "Raw" }));
  const chart = page.getByRole("img", { name: /bit 0/ });
  await expect(chart).toBeVisible();
  await chart.scrollIntoViewIfNeeded();
  await recording.add(4);
  recording.save(`${FOLDER}/run.gif`);

  // the dashboard shows the last jobs
  await run(page, "bell-again");
  await run(page, "bell-once-more");
});

test("the pages of a user", async ({ page, browser }) => {
  const other = await (await browser.newContext()).newPage();
  await logIn(other, "marie@example.com");
  await book(other, { day: 1, hour: 13, minutes: 150 });
  await book(other, { day: 4, hour: 9, minutes: 120 });
  await other.context().close();
  await logIn(page, USER);
  await chooseProject(page);
  await book(page, { day: 0, hour: 9, minutes: 120 });
  await book(page, { day: 2, hour: 10, minutes: 180 });
  await book(page, { day: 3, hour: 12, minutes: 90 });

  await page.goto("/");
  await expect(page.getByRole("row", { name: /bell-once-more/ })).toBeVisible();
  await takePicture(page, "dashboard");
  await page.goto("/chips/sim_2q");
  await takePicture(page, "chip");
  await page.goto("/chips/sim_2q/bookings");
  await page.getByRole("button", { name: "Next" }).click();
  await expect(page.getByText("Booked").first()).toBeVisible();
  await takePicture(page, "bookings");
});

test("a chip is calibrated", async ({ page }) => {
  await logIn(page, ADMINISTRATOR);
  await page.goto("/admin/chips/sim_2q");
  const recording = new Recording(page);
  await recording.click(page.getByRole("button", { name: "Run Full" }));
  const dialog = page.getByRole("dialog");
  await recording.click(dialog.getByRole("button", { name: "Run" }));
  await expect(page.getByRole("progressbar")).toBeVisible({ timeout: RUN_TIMEOUT });
  await page.getByRole("heading", { name: "sim_2q" }).scrollIntoViewIfNeeded();

  await recordSteps(page, recording);

  for (const name of ["Rabi oscillations", "Resonator spectroscopy"]) {
    await recording.click(getStep(page, name));
    await expect(getChart(page, name)).toBeVisible();
    await recording.add(2.5);
  }
  recording.save(`${FOLDER}/calibration.gif`);

  await page.getByRole("link", { name: "Full" }).first().click();
  await getStep(page, "Resonator spectroscopy").click();
  await expect(getChart(page, "Resonator spectroscopy")).toBeVisible();
  await takePicture(page, "calibration");
});

/** Adds the page at each new step of the calibration, until it has ended. */
async function recordSteps(page: Page, recording: Recording) {
  const progress = page.getByText(/^Step \d+ of \d+/);
  await expect(progress).toBeVisible();
  const end = Date.now() + CALIBRATION_TIMEOUT;
  let last = "";
  while ((await progress.isVisible()) && Date.now() < end) {
    const step = await progress.textContent({ timeout: 1000 }).catch(() => null);
    if (step && step !== last) {
      last = step;
      await page.locator("ol button[aria-pressed=true]").scrollIntoViewIfNeeded();
      await recording.add(0.5);
    }
    await page.waitForTimeout(300);
  }
  await expect(page.getByText("successful").first()).toBeVisible();
}

/** The step of a calibration in its graph. */
function getStep(page: Page, name: string) {
  return page.locator("ol").getByRole("button", { name: new RegExp(`^${name} `) });
}

/** What a step measured of a qubit. */
function getChart(page: Page, name: string) {
  return page.getByRole("img", { name: `${name} of` });
}

/** Chooses the project that the time is taken from. */
async function chooseProject(page: Page) {
  await page.getByRole("combobox", { name: "Project" }).click();
  await page.getByRole("option", { name: PROJECT }).click();
}

/** Runs the example once more, as a file of its own, and waits for its result. */
async function run(page: Page, name: string) {
  await page.getByLabel("Files to upload").setInputFiles({
    name: `${name}.qasm`,
    mimeType: "",
    buffer: Buffer.from(BELL_CIRCUIT),
  });
  await page.getByRole("button", { name: `${name}.qasm`, exact: true }).click();
  const editor = page.getByRole("tabpanel", { name: `${name}.qasm` });
  await expect(editor.locator(".cm-content")).toContainText("OPENQASM");
  await page.getByRole("button", { name: "Run" }).click();
  const result = page.getByRole("tabpanel", { name: "Results" });
  await expect(result).toContainText(name);
  await expect(result).toContainText("successful", { timeout: RUN_TIMEOUT });
}

/** Books the chip for some minutes of next week, where Monday is day 0. */
async function book(page: Page, { day, hour, minutes }: Booking) {
  const monday = DateTime.utc().startOf("week").plus({ weeks: 1 });
  const start = monday.plus({ days: day, hours: hour });
  const response = await page.request.post("/api/v1/devices/sim_2q/bookings", {
    headers: { Origin: CLOUD_URL },
    data: {
      starts_at: start.toISO(),
      ends_at: start.plus({ minutes }).toISO(),
    },
  });
  expect(response.ok(), await response.text()).toBe(true);
}

interface Booking {
  day: number;
  hour: number;
  minutes: number;
}

/** Takes a picture of the page, once all of it is there. */
async function takePicture(page: Page, name: string) {
  await page.waitForLoadState("networkidle");
  await page.screenshot({ path: `${FOLDER}/${name}.png` });
}
