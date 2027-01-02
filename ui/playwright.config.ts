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

import { defineConfig, devices } from "@playwright/test";
import { CLOUD_URL } from "./playwright/cloud/addresses";

export default defineConfig({
  testDir: "./playwright",
  forbidOnly: !!process.env.CI,
  // the tests share one cloud
  workers: 1,
  reporter: process.env.CI ? "list" : [["list"], ["html", { open: "never" }]],
  use: { baseURL: CLOUD_URL, trace: "retain-on-failure" },
  projects: [{ name: "chromium", use: devices["Desktop Chrome"] }],
  webServer: {
    command: "node playwright/cloud/start.ts",
    wait: { stdout: /The cloud is ready/ },
    // beside the traces of the tests that fail, which the CI keeps too
    env: { QRACE_LOGS: "test-results/programs", QRACE_RUNNER_LOG_LEVEL: "INFO" },
    // it stops its programs and deletes what they kept
    gracefulShutdown: { signal: "SIGTERM", timeout: 30_000 },
  },
});
