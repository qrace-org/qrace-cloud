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

import { type Browser, expect, type Locator, type Page, test } from "@playwright/test";
import { ADMINISTRATOR, CLOUD_URL } from "./cloud/addresses";
import { logIn } from "./utils/login";
import { setPassphrase } from "./utils/passphrase";
import { createProject } from "./utils/projects";

const PROJECT = "Vacuum";
const CIRCUIT = [
  "OPENQASM 3.0;",
  'include "stdgates.inc";',
  "qubit[1] q;",
  "bit[1] c;",
  "x q[0];",
  "c[0] = measure q[0];",
].join("\n");
const PASSPHRASE = "correct horse battery";
const RUN_TIMEOUT = 60_000;
const FETCH_TIMEOUT = 45_000;
// the cloud asks each chip every 30 seconds to delete its copies, and the page asks the cloud every 10
const CONVERSION_TIMEOUT = 90_000;

test("shows a lock wherever something of an encrypted project is, and no other", async ({
  page,
  browser,
}) => {
  test.setTimeout(2 * RUN_TIMEOUT + 2 * FETCH_TIMEOUT + CONVERSION_TIMEOUT);
  const administrator = await openWindow(browser, ADMINISTRATOR);
  await logIn(page, "katharine@example.com");
  await createProject(browser, PROJECT, "katharine@example.com");
  await setPassphrase(page, PASSPHRASE);
  // before the page Run is there, which would take the file for the project from before
  await chooseProject(page, PROJECT);
  await page.goto("/run");
  await runCircuit(page);
  await createToken(page);
  await checkLocks(page, 0);
  await checkLocksOfAdministrator(administrator, 0);

  await switchEncryption(page, PROJECT, "Encrypt");

  const panel = page.getByRole("dialog");
  await expect(getLocks(panel)).toHaveCount(1, { timeout: CONVERSION_TIMEOUT });
  await expect(panel.getByText("Waiting for")).toHaveCount(0);
  await getLocks(panel).hover();
  await expect(page.getByRole("tooltip")).toHaveText("Encrypted");
  await checkLocks(page, 1);
  await checkLocksOfAdministrator(administrator, 1);

  await switchEncryption(page, PROJECT, "Stop encrypting");

  await expect(getLocks(page.getByRole("dialog"))).toHaveCount(0);
  await checkLocks(page, 0);
  await administrator.context().close();
});

test("lets a member in once both have compared their codes", async ({
  page: owner,
  browser,
}) => {
  const member = await openWindow(browser, "jocelyn@example.com");
  await setPassphrase(member, PASSPHRASE);
  await logIn(owner, "cecilia@example.com");
  const id = await createProject(browser, "Stars", "cecilia@example.com");
  const added = await owner.request.post(`/api/v1/projects/${id}/members`, {
    headers: { Origin: CLOUD_URL },
    data: { email: "jocelyn@example.com" },
  });
  expect(added.ok()).toBe(true);
  await setPassphrase(owner, PASSPHRASE);
  await switchEncryption(owner, "Stars", "Encrypt");
  const projectCode = await readCode(owner.getByRole("dialog"));

  await member.goto("/run");
  await chooseProject(member, "Stars");
  const memberCode = await readCode(member.getByRole("main"));
  await owner.getByRole("button", { name: "Confirm jocelyn@example.com" }).click();
  const question = owner.getByRole("dialog", { name: memberCode });
  await question.getByRole("button", { name: "Confirm" }).click();
  await expect(question).toHaveCount(0);

  await member.reload();
  await expect(member.getByText(projectCode)).toBeVisible();
  await member.getByRole("button", { name: "Accept" }).click();
  await member.getByRole("dialog").getByRole("button", { name: "Accept" }).click();

  await expect(member.getByText("No files")).toBeVisible();
  await member.context().close();
});

test("encrypts a new project from its start", async ({ page, browser }) => {
  await logIn(page, "annie@example.com");
  await page.goto("/requests?new=new-project");
  await page.getByLabel("Name").fill("Spectra");
  await page.getByRole("switch", { name: "Encryption" }).click();
  await page.getByLabel("Reason").fill("It is secret.");
  await page.getByRole("button", { name: "Submit" }).click();
  await expect(page.getByRole("row", { name: "New project for Spectra" })).toBeVisible();

  const administrator = await openWindow(browser, ADMINISTRATOR);
  const waiting = await administrator.request.get("/api/v1/requests?to_decide=true");
  const { data } = await waiting.json();
  const { id } = data.find(({ email }: { email: string }) => email === "annie@example.com");
  const decided = await administrator.request.post(`/api/v1/requests/${id}/decision`, {
    headers: { Origin: CLOUD_URL },
    data: { is_granted: true, answer: "" },
  });
  expect(decided.ok(), await decided.text()).toBe(true);
  await administrator.context().close();

  await setPassphrase(page, PASSPHRASE);
  await page.goto("/run");
  await chooseProject(page, "Spectra");
  await expect(getLocks(page.getByRole("region", { name: "Files" }))).toHaveCount(1);
});

/** Looks for the locks in each place that shows the project or its job, and for none at the personal project. */
async function checkLocks(page: Page, count: number) {
  await page.goto("/projects");
  const row = page.getByRole("row", { name: PROJECT });
  await expectLocks(row, count);
  await expectLocks(page.getByRole("row", { name: "Personal" }), 0);
  await row.click();
  await expectLocks(page.getByRole("dialog"), count);

  await page.goto("/tokens");
  await expectLocks(page.getByRole("row", { name: "My laptop" }), count);
  const select = page.getByRole("combobox", { name: "Project" });
  await expectLocks(select, count);
  await checkOptions(page, select, count);
  await page.getByRole("button", { name: "New token" }).click();
  await checkOptions(page, page.getByRole("dialog").getByLabel("Project", { exact: true }), count);

  await page.goto("/requests?new=time");
  await checkOptions(page, page.getByRole("dialog").getByLabel("Project", { exact: true }), count);

  await page.goto("/");
  await expectLocks(page.getByRole("row", { name: /flip/ }), count);

  await page.goto("/run");
  await expectLocks(page.getByRole("region", { name: "Files" }), count);
  await page.getByRole("tab", { name: "Jobs" }).click();
  const job = page.getByRole("row", { name: /flip/ });
  await expectLocks(job, count);
  await job.getByRole("link").click();
  const title = page.getByRole("heading", { name: /flip/ });
  await expectLocks(title, count);
}

/** Looks for the lock of the project in what an administrator sees of it. */
async function checkLocksOfAdministrator(page: Page, count: number) {
  await page.goto("/admin/projects");
  // there are more than a page of them
  await page.getByRole("searchbox").fill(PROJECT);
  const row = page.getByRole("row", { name: PROJECT });
  await expectLocks(row, count);
  await row.click();
  await expectLocks(page.getByRole("dialog"), count);
}

async function checkOptions(page: Page, select: Locator, count: number) {
  await select.click();
  await expectLocks(page.getByRole("option", { name: PROJECT }), count);
  await expectLocks(page.getByRole("option", { name: "Personal" }), 0);
  await page.keyboard.press("Escape");
}

async function expectLocks(place: Locator, count: number) {
  await expect(place).toBeVisible();
  await expect(getLocks(place)).toHaveCount(count);
}

function getLocks(place: Locator): Locator {
  return place.getByLabel("Encrypted", { exact: true });
}

async function readCode(place: Locator): Promise<string> {
  return place.getByText(/^([0-9A-Z]{4}-){3}[0-9A-Z]{4}$/i).first().innerText();
}

/** Turns the encryption of a project on or off, and leaves its panel open. */
async function switchEncryption(page: Page, project: string, answer: string) {
  await page.goto("/projects");
  await page.getByRole("row", { name: project }).click();
  await page.getByRole("switch", { name: "Encryption" }).click();
  const button = page.getByRole("button", { name: answer, exact: true });
  // it is refused until the cloud has fetched what the last job measured
  await expect(async () => {
    await button.click();
    await expect(button).toHaveCount(0, { timeout: 2000 });
  }).toPass({ timeout: FETCH_TIMEOUT });
}

async function runCircuit(page: Page) {
  await page.getByLabel("Files to upload").setInputFiles({
    name: "flip.qasm",
    mimeType: "",
    buffer: Buffer.from(CIRCUIT),
  });
  await page.getByRole("button", { name: "flip.qasm", exact: true }).click();
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.getByText("Successful")).toBeVisible({ timeout: RUN_TIMEOUT });
}

/** Makes a token for the project that is chosen. */
async function createToken(page: Page) {
  await page.goto("/tokens");
  await page.getByRole("button", { name: "New token" }).click();
  await page.getByLabel("Name").fill("My laptop");
  await page.getByRole("button", { name: "Create" }).click();
  await page.getByRole("button", { name: "Done" }).click();
}

async function chooseProject(page: Page, name: string) {
  await page.getByRole("combobox", { name: "Project" }).click();
  await page.getByRole("option", { name }).click();
}

async function openWindow(browser: Browser, email: string): Promise<Page> {
  const page = await (await browser.newContext()).newPage();
  await logIn(page, email);
  return page;
}
