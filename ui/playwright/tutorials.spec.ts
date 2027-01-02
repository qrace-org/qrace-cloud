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

import { readdirSync } from "node:fs";
import { join } from "node:path";
import { type Browser, expect, type Page, test } from "@playwright/test";
import { ADMINISTRATOR, CLOUD_URL } from "./cloud/addresses";
import { logIn } from "./utils/login";
import { createProject } from "./utils/projects";

const FOLDER = join(import.meta.dirname, "../tutorials");
// a job is compiled and simulated, which takes seconds
const RUN_TIMEOUT = 60_000;
/** Of each program, the percentage of an outcome at least and at most, as its tutorial says it. */
const EXPECTED: Record<string, [outcome: string, least: number, most: number]> =
  {
    "1-coin/coin.qasm": ["1", 40, 60],
    "1-coin/twice.qasm": ["0", 95, 100],
    "2-pair/two-coins.qasm": ["11", 18, 32],
    "2-pair/pair.qasm": ["11", 38, 60],
    "3-search/search.qasm": ["11", 80, 100],
    "4-memory/one.qasm": ["0", 15, 40],
    "4-memory/between.qasm": ["1", 8, 27],
    "5-pulse/pulse.qasm": ["1", 10, 30],
    "6-gate/own-x.qasm": ["1", 90, 100],
    "6-gate/echo.qasm": ["0", 80, 100],
  };
const PROGRAMS = readdirSync(FOLDER, { recursive: true })
  .map(String)
  .filter((path) => path.endsWith(".qasm"));

test("has all programs of the tutorials run", () => {
  expect(Object.keys(EXPECTED).sort()).toEqual(PROGRAMS.sort());
});

for (const [path, [outcome, least, most]] of Object.entries(EXPECTED)) {
  test(`runs ${path} of the tutorials`, async ({ page, browser }) => {
    test.setTimeout(2 * RUN_TIMEOUT);
    const [folder, name] = path.split("/");
    await openProject(browser, page, path);

    await page.getByRole("button", { name: "Tutorials" }).click();
    const pane = page.getByRole("region", { name: "Tutorials" });
    const place = readdirSync(FOLDER).sort().indexOf(folder);
    await pane.getByRole("listitem").nth(place).getByRole("button").click();
    await pane.getByRole("button", { name: `Open ${name}` }).click();
    await expect(page.getByRole("tab", { name })).toBeVisible();
    await expect(page.locator(".cm-content")).toBeVisible();
    await page.getByRole("button", { name: "Run" }).click();

    await expect(page.getByText("Successful")).toBeVisible({
      timeout: RUN_TIMEOUT,
    });
    const row = page.getByRole("row", { name: new RegExp(`^${outcome} `) });
    const share = Number(/([\d.]+)%/.exec(await row.innerText())![1]);
    expect(share).toBeGreaterThanOrEqual(least);
    expect(share).toBeLessThanOrEqual(most);
    // one reads on
    await expect(
      pane.getByRole("button", { name: `Open ${name}` }),
    ).toBeVisible();
  });
}

test("reads a tutorial with the keyboard alone, and in a narrow window", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await logIn(page, "maud@example.com");
  await page.goto("/run");

  await page.getByRole("button", { name: "Tutorials" }).press("Enter");
  const pane = page.getByRole("region", { name: "Tutorials" });
  await pane.getByRole("button", { name: "A coin in the air" }).press("Enter");
  const text = pane.getByRole("group", { name: "Text" });
  await expect(text).toBeFocused();
  await page.keyboard.press("End");
  await expect(text.getByRole("listitem").last()).toBeInViewport();

  await page.setViewportSize({ width: 375, height: 800 });
  await expect(
    pane.getByRole("heading", { name: "A coin in the air" }),
  ).toBeVisible();
  // the menu takes a moment to fold
  await expect
    .poll(() => page.evaluate(() => document.documentElement.scrollWidth))
    .toBe(375);

  await pane.getByRole("button", { name: "Close tutorials" }).press("Enter");
  await expect(pane).toBeHidden();
  expect(errors).toEqual([]);
});

test("offers the frames of the chip", async ({ page, browser }) => {
  await openProject(browser, page, "frames");
  await page.getByRole("button", { name: "Example" }).click();
  await page.locator(".cm-content").click();
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.type("q13_dr");
  await expect(page.getByRole("option", { name: /^q13_drive/ })).toBeVisible();
});

/** Opens the page Run with an empty project, whose jobs may have pulses. */
async function openProject(browser: Browser, page: Page, name: string) {
  const email = "emmy@example.com";
  // the cloud knows nobody who was never there
  await logIn(page, email);
  const id = await createProject(browser, name, email);
  const context = await browser.newContext();
  await logIn(await context.newPage(), ADMINISTRATOR);
  const answer = await context.request.patch(`/api/v1/projects/${id}`, {
    headers: { Origin: CLOUD_URL },
    data: { is_pulse_allowed: true },
  });
  expect(answer.ok(), await answer.text()).toBe(true);
  await context.close();
  await page.goto("/run");
  await page.getByRole("combobox", { name: "Project" }).click();
  await page.getByRole("option", { name }).click();
  await expect(page.getByText("No files")).toBeVisible();
}
