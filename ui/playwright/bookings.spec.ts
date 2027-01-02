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


import { type Browser, expect, type Page, test } from "@playwright/test";
import { DateTime } from "luxon";
import { ADMINISTRATOR, CLOUD_URL, CONTROL_URL } from "./cloud/addresses";
import { approve } from "./utils/approve";
import { logIn } from "./utils/login";
import { createProject } from "./utils/projects";

const ADDRESS = "/chips/sim_2q/bookings";
const API = "/api/v1/devices/sim_2q/bookings";
const headers = { Origin: CLOUD_URL };

test("books a chip, and cancels the booking, while others see that it is taken", async ({
  page,
  browser,
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  const start = getDay(1).set({ hour: 10 });
  await logIn(page, "ida@example.com");
  await page.goto("/chips/sim_2q");
  await page.getByRole("link", { name: "View all" }).click();
  await expect(page.getByText(/^Time zone: \S+/)).toBeVisible();
  await page.getByRole("button", { name: "New booking" }).click();
  await page.getByLabel("Start").fill(start.toFormat("yyyy-MM-dd'T'HH:mm"));
  await page.getByRole("spinbutton", { name: "Duration" }).fill("1");
  await page.getByRole("button", { name: "Book", exact: true }).click();
  await expect(page.getByText("Min 2 min")).toBeVisible();
  await page.getByRole("spinbutton", { name: "Duration" }).fill("90");
  await page.getByRole("button", { name: "Book", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Booking", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Close" }).click();
  await showNextWeek(page);
  await expect(getBooking(page, "You")).toBeVisible();

  const other = await openBookings(browser, "edith@example.com");
  await showNextWeek(other);
  await expect(getBooking(other, "Booked")).toBeVisible();
  await expect(other.getByText("ida@example.com")).not.toBeAttached();
  await getBooking(other, "Booked").click();
  await expect(other.getByRole("heading", { name: "Booking", exact: true })).toBeVisible();
  await expect(other.getByRole("button", { name: "Cancel booking" })).not.toBeAttached();
  await other.getByRole("button", { name: "Close" }).click();

  await getBooking(page, "You").click();
  await page.getByRole("button", { name: "Cancel booking" }).click();
  await page.getByRole("dialog", { name: "Cancel booking?" })
    .getByRole("button", { name: "Cancel booking" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  // they see it without a reload
  await expect(getBooking(other, "Booked")).toHaveCount(0);
  await expect(getBooking(page, "You")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("books for a project, whose members see it as theirs", async ({ page, browser }) => {
  await logIn(page, "tatiana@example.com");
  const id = await createProject(browser, "Transmons", "tatiana@example.com");
  const member = await openBookings(browser, "cecilia@example.com");
  const added = await page.request.post(`/api/v1/projects/${id}/members`, {
    headers,
    data: { email: "cecilia@example.com" },
  });
  expect(added.ok(), await added.text()).toBe(true);
  const other = await openBookings(browser, "edith@example.com");
  await page.goto(ADDRESS);

  await page.getByRole("button", { name: "New booking" }).click();
  await page.getByRole("combobox", { name: "For" }).click();
  await page.getByRole("option", { name: "Transmons" }).click();
  await page.getByLabel("Start").fill(getDay(6).set({ hour: 10 }).toFormat("yyyy-MM-dd'T'HH:mm"));
  await page.getByRole("button", { name: "Book", exact: true }).click();
  await expect(page.getByRole("dialog")).toContainText("ProjectTransmons");
  await page.getByRole("button", { name: "Close" }).click();

  await showNextWeek(member);
  await getBooking(member, "Transmons").click();
  await expect(member.getByRole("dialog")).toContainText("ProjectTransmons");
  await expect(member.getByRole("button", { name: "Cancel booking" })).not.toBeAttached();
  await showNextWeek(other);
  await expect(getBooking(other, "Project")).toBeVisible();
  await expect(other.getByText("Transmons")).not.toBeAttached();

  await showNextWeek(page);
  await getBooking(page, "Transmons").click();
  await page.getByRole("button", { name: "Cancel booking" }).click();
  await page.getByRole("dialog", { name: "Cancel booking?" })
    .getByRole("button", { name: "Cancel booking" }).click();
  await expect(getBooking(other, "Project")).toHaveCount(0);
});

test("books for calibration with leave and an approval, until the leave is taken back", async ({
  page,
  browser,
}) => {
  const admin = await (await browser.newContext()).newPage();
  await logIn(admin, ADMINISTRATOR);
  await logIn(page, "rosalyn@example.com");
  await page.goto("/requests?new=calibration");
  await page.getByRole("combobox", { name: "Chip" }).click();
  await page.getByRole("option", { name: "sim_2q" }).click();
  await page.getByLabel("Reason").fill("A thesis on drift.");
  await page.getByRole("button", { name: "Submit" }).click();
  await expect(page.getByRole("row", { name: "Calibration access for sim_2q" })).toBeVisible();

  await admin.goto("/approvals");
  await admin.getByRole("row", { name: /Calibration access for sim_2q.*rosalyn/ }).click();
  await approve(admin);
  await expect(admin.getByRole("dialog").getByRole("status")).toHaveText("approved");

  await page.goto(ADDRESS);
  await page.getByRole("button", { name: "New booking" }).click();
  await page.getByRole("combobox", { name: "Type" }).click();
  await page.getByRole("option", { name: "Calibration", exact: true }).click();
  await page.getByLabel("Start").fill(getDay(7).set({ hour: 10 }).toFormat("yyyy-MM-dd'T'HH:mm"));
  await page.getByLabel("Reason").fill("To see it drift.");
  await page.getByRole("button", { name: "Book", exact: true }).click();
  await expect(page.getByRole("dialog")).toContainText("StatuspendingTypeCalibration");
  await page.getByRole("button", { name: "Close" }).click();
  await showNextWeek(page);
  await expect(getBooking(page, "You – Calibration (pending)")).toBeVisible();

  await admin.goto("/approvals");
  await admin.getByRole("row", { name: /^Booking for sim_2q.*rosalyn/ }).click();
  await expect(admin.getByRole("dialog")).toContainText("To see it drift.");
  await approve(admin);
  await expect(admin.getByRole("dialog").getByRole("status")).toHaveText("approved");
  // they see it without a reload
  await expect(getBooking(page, "pending")).toHaveCount(0);
  await expect(getBooking(page, "You – Calibration")).toBeVisible();

  await admin.goto("/admin/users");
  await admin.getByRole("row", { name: "rosalyn@example.com" }).click();
  await admin.getByRole("switch", { name: "Calibration access to sim_2q" }).click();
  await admin.getByRole("dialog", { name: "Remove calibration access to “sim_2q”?" })
    .getByRole("button", { name: "Remove" }).click();
  await expect(getBooking(page, "You – Calibration")).toHaveCount(0);
  await page.getByRole("button", { name: "New booking" }).click();
  await expect(page.getByLabel("Start")).toBeVisible();
  await expect(page.getByRole("combobox", { name: "Type" })).toHaveCount(0);
  await admin.context().close();
});

test("says that somebody has booked a time before one asks for it", async ({
  page,
  browser,
}) => {
  const start = getDay(2).set({ hour: 10 });
  const other = await openBookings(browser, "inge@example.com");
  const id = await book(other, start);
  await logIn(page, "margaret@example.com");
  await page.goto(ADDRESS);

  await page.getByRole("button", { name: "New booking" }).click();
  await page.getByLabel("Start").fill(start.plus({ minutes: 30 }).toFormat("yyyy-MM-dd'T'HH:mm"));
  await page.getByRole("button", { name: "Book", exact: true }).click();

  await expect(page.getByText(/^Overlaps 10:00/)).toBeVisible();
  await other.request.delete(`${API}/${id}`, { headers });
});

test("says in one's own time that somebody was faster", async ({ page, browser }) => {
  const start = getDay(2).set({ hour: 14 });
  await logIn(page, "chandra@example.com");
  // or the page could hear of it in time, and say so itself
  await page.route("/api/v1/events", (route) => route.abort());
  await page.goto(ADDRESS);
  await page.getByRole("button", { name: "New booking" }).click();
  await page.getByLabel("Start").fill(start.toFormat("yyyy-MM-dd'T'HH:mm"));
  const other = await openBookings(browser, "vera.r@example.com");
  const id = await book(other, start);

  try {
    await page.getByRole("button", { name: "Book", exact: true }).click();

    await expect(page.getByRole("alert")).toHaveText(/^Overlaps 2:00.*3:00/);
  } finally {
    await other.request.delete(`${API}/${id}`, { headers });
  }
});

test("shows an administrator who has booked, and lets them cancel it", async ({
  page,
  browser,
}) => {
  const other = await openBookings(browser, "valentina@example.com");
  await book(other, getDay(3).set({ hour: 10 }));
  await logIn(page, ADMINISTRATOR);
  await page.goto(ADDRESS);
  await showNextWeek(page);

  await getBooking(page, "valentina@example.com").click();
  await expect(page.getByRole("dialog").getByText("valentina@example.com")).toBeVisible();
  await page.getByRole("button", { name: "Cancel booking" }).click();
  await page.getByRole("dialog", { name: "Cancel booking?" })
    .getByRole("button", { name: "Cancel booking" }).click();

  // which hides the calendar until it is done
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(getBooking(page, "valentina@example.com")).toHaveCount(0);
});

test("offers the time that is drawn on the calendar", async ({ page }) => {
  await logIn(page, "sally@example.com");
  await page.goto(ADDRESS);
  await showNextWeek(page);
  const calendar = page.getByRole("region", { name: "Calendar" });
  const box = (await calendar.boundingBox())!;
  // the middle of the seven days is a Thursday
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];

  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y + 60, { steps: 5 });
  await page.mouse.up();

  await expect(page.getByRole("heading", { name: "New booking" })).toBeVisible();
  await expect(page.getByLabel("Start")).toHaveValue(new RegExp(`^${getDay(4).toISODate()}T`));
  expect(Number(await page.getByRole("spinbutton", { name: "Duration" }).inputValue())).toBeGreaterThan(30);
});

test("books and opens a booking with the keyboard, on a phone", async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 });
  await logIn(page, "mildred@example.com");
  await page.goto(ADDRESS);
  await page.getByRole("button", { name: "New booking" }).press("Enter");
  await page.getByLabel("Start").fill(getDay(5).set({ hour: 9 }).toFormat("yyyy-MM-dd'T'HH:mm"));
  await page.getByRole("spinbutton", { name: "Duration" }).press("Enter");
  await expect(page.getByRole("heading", { name: "Booking", exact: true })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "New booking" })).toBeFocused();

  await page.getByRole("button", { name: "Next" }).press("Enter");
  const booking = getBooking(page, "You");
  await expect(booking).toBeVisible();
  await booking.focus();
  await page.keyboard.press("Enter");

  await expect(page.getByRole("heading", { name: "Booking", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Cancel booking" }).press("Enter");
  await page.getByRole("dialog", { name: "Cancel booking?" })
    .getByRole("button", { name: "Cancel booking" }).press("Enter");
  await expect(page.getByText("No bookings")).toBeVisible();
  await expect(page.getByRole("region", { name: "Calendar" })).toBeFocused();
});

test("says why there is no calendar while the chip is offline", async ({ page }) => {
  await logIn(page, "jocelyn@example.com");
  const isListening = page.waitForResponse("/api/v1/events");
  await page.goto(ADDRESS);
  await isListening;

  try {
    await page.request.post(`${CONTROL_URL}/stop-runner`);

    await expect(page.getByText("Chip offline")).toBeVisible();
    await expect(page.getByRole("button", { name: "New booking" })).not.toBeAttached();
  } finally {
    await page.request.post(`${CONTROL_URL}/start-runner`);
  }
  await expect(page.getByRole("region", { name: "Calendar" })).toBeVisible();
});

test("keeps what one has typed while the chip is offline for a moment", async ({ page }) => {
  await logIn(page, "williamina@example.com");
  const isListening = page.waitForResponse("/api/v1/events");
  await page.goto(ADDRESS);
  await isListening;
  await page.getByRole("button", { name: "New booking" }).click();
  await page.getByRole("spinbutton", { name: "Duration" }).fill("77");

  try {
    await page.request.post(`${CONTROL_URL}/stop-runner`);
    await expect(page.getByText("Chip offline")).toBeVisible();
    await expect(page.getByRole("spinbutton", { name: "Duration" })).toHaveValue("77");
  } finally {
    await page.request.post(`${CONTROL_URL}/start-runner`);
  }

  await expect(page.getByText("Chip offline")).toHaveCount(0);
  await expect(page.getByRole("spinbutton", { name: "Duration" })).toHaveValue("77");
});

/** A day of the next week, which is all to come, from 1 for Monday. */
function getDay(weekday: number): DateTime<true> {
  return DateTime.now().startOf("week").plus({ weeks: 1, days: weekday - 1 });
}

async function openBookings(browser: Browser, email: string): Promise<Page> {
  const page = await (await browser.newContext()).newPage();
  await logIn(page, email);
  const isListening = page.waitForResponse("/api/v1/events");
  await page.goto(ADDRESS);
  await isListening;
  return page;
}

async function book(page: Page, start: DateTime<true>): Promise<string> {
  const data = {
    starts_at: start.toUTC().toISO(),
    ends_at: start.plus({ hours: 1 }).toUTC().toISO(),
  };
  const response = await page.request.post(API, { headers, data });
  expect(response.status(), await response.text()).toBe(201);
  return (await response.json()).id;
}

async function showNextWeek(page: Page) {
  await page.getByRole("button", { name: "Next" }).click();
}

function getBooking(page: Page, title: string) {
  return page.getByRole("region", { name: "Calendar" })
    .getByRole("button").filter({ hasText: title });
}
