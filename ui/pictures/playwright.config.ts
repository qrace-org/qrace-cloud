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

import { defineConfig } from "@playwright/test";
import base from "../playwright.config";

/** Takes the pictures of the documentation, of the same cloud and simulated chip that the browser tests start. */
export default defineConfig({
  ...base,
  testDir: ".",
  reporter: "list",
  // all through a calibration
  timeout: 10 * 60_000,
  use: {
    ...base.use,
    trace: "off",
    viewport: { width: 1280, height: 800 },
    // pictures are sharp when they are enlarged
    deviceScaleFactor: 2,
  },
  projects: [{ name: "chromium" }],
  webServer: { ...base.webServer, cwd: ".." } as typeof base.webServer,
});
