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


import { type Browser, expect } from "@playwright/test";
import { ADMINISTRATOR, CLOUD_URL } from "../cloud/addresses";
import { logIn } from "./login";

/** Has the administrator make a project with two hours for its owner, and gives its id. */
export async function createProject(
  browser: Browser,
  name: string,
  owner: string,
): Promise<string> {
  const context = await browser.newContext();
  await logIn(await context.newPage(), ADMINISTRATOR);
  const response = await context.request.post("/api/v1/projects", {
    headers: { Origin: CLOUD_URL },
    data: { name, owner_email: owner, qpu_seconds: 7200 },
  });
  expect(response.status(), await response.text()).toBe(201);
  const { id } = await response.json();
  await context.close();
  return id;
}
