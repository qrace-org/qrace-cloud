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


import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { Suspense } from "react";
import { MemoryRouter } from "react-router-dom";
import { expect, it, vi } from "vitest";
import { PrivacyPage } from "../privacy";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

const RETENTION = {
  job_days: null,
  request_days: 365,
  notice_days: 1,
  audit_days: 365,
  unused_account_days: null,
  warning_days: 30,
};

it("shows what the operator says, and how long things are kept", async () => {
  await renderPage({
    controller: "The Lab",
    contact: "privacy@example.com",
    policy_url: "https://example.com/privacy",
    retention: RETENTION,
  });

  expect(screen.getByText("The Lab")).toBeVisible();
  expect(screen.getByRole("link", { name: "privacy@example.com" })).toHaveAttribute(
    "href",
    "mailto:privacy@example.com",
  );
  expect(screen.getByRole("link", { name: /^https/ })).toHaveAttribute(
    "href",
    "https://example.com/privacy",
  );
  expect(getValue("Requests")).toHaveTextContent("365 days");
  expect(getValue("Notifications")).toHaveTextContent(/^1 day$/);
  expect(getValue("Jobs")).toHaveTextContent("Until deleted");
});

it("leaves out what the operator does not say", async () => {
  await renderPage({ contact: "The front desk", retention: RETENTION });

  expect(screen.getByText("The front desk")).toBeVisible();
  expect(screen.queryByRole("link", { name: "The front desk" })).not.toBeInTheDocument();
  expect(screen.queryByText("Name")).not.toBeInTheDocument();
});

it("warns before an unused account is deleted", async () => {
  await renderPage({ retention: { ...RETENTION, unused_account_days: 730 } });

  expect(getValue("Unused accounts")).toHaveTextContent("730 days");
  expect(screen.getByRole("button", { name: "About Unused accounts" })).toBeVisible();
  expect(screen.queryByText("Operator")).not.toBeInTheDocument();
});

async function renderPage(answer: object) {
  fetch.mockResolvedValue(new Response(JSON.stringify(answer)));
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter>
        <Suspense>
          <PrivacyPage />
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
  await screen.findByRole("heading", { name: "Privacy" });
}

function getValue(label: string) {
  return screen.getByText(label).nextSibling;
}
