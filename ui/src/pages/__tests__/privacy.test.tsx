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
import { cleanup, render, screen } from "@testing-library/react";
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

const OPERATOR = {
  controller: "The Lab",
  contact: "privacy@example.com",
  legal_basis: { service: "Contract", security: "Interest", statistics: "Consent" },
  recipients: "The Host runs our servers.",
  transfers: "None.",
  authority: "The Authority",
  log_days: 30,
};

it("says what the operator set, and how long things are kept", async () => {
  await renderPage({ ...OPERATOR, retention: RETENTION });

  expect(screen.getByText("The Lab is responsible for your personal data.")).toBeVisible();
  expect(screen.getAllByRole("link", { name: "privacy@example.com" })[0]).toHaveAttribute(
    "href",
    "mailto:privacy@example.com",
  );
  expect(getCell(/^Run your jobs/)).toHaveTextContent("Contract");
  expect(getCell("Statistics on the use of the chips")).toHaveTextContent("Consent");
  expect(screen.getByText("The Host runs our servers.")).toBeVisible();
  expect(screen.getByRole("heading", { name: /^Transfers/ })).toBeVisible();
  expect(screen.getByText("You can also complain to The Authority.")).toBeVisible();
  expect(getCell("Jobs")).toHaveTextContent(/^Until you delete them$/);
  expect(getCell("Bookings")).toHaveTextContent(/delete your account$/);
  expect(getCell("Requests")).toHaveTextContent("365 days after they are decided");
  expect(getCell("Notifications")).toHaveTextContent("1 day after you got them");
  expect(getCell("Logs")).toHaveTextContent("30 days");
});

it("says who can read the circuits and results of a job", async () => {
  await renderPage({ legal_basis: {}, retention: RETENTION });

  expect(screen.getByText(/but not its circuits, results or errors/)).toBeVisible();
  expect(screen.getByText(/^Whoever runs the server of this service can read/)).toBeVisible();
  expect(screen.getByText(/Whoever runs such a computer can read the jobs/)).toBeVisible();
});

it("says what is kept about keys, and for how long", async () => {
  await renderPage({ legal_basis: {}, retention: RETENTION });

  expect(screen.getByText("Keys:").closest("li")).toHaveTextContent(
    /your private key, encrypted.*neither the passphrase nor the recovery code/,
  );
  expect(getCell("Keys")).toHaveTextContent("Until you delete your passphrase or your account");
  expect(screen.getByText(/^Your browser opens encrypted projects until you sign out/)).toBeVisible();
  expect(screen.getByText(/not the files and jobs of encrypted projects/)).toBeVisible();
});

it("leaves out what the operator did not set, with its headings", async () => {
  await renderPage({ legal_basis: {}, retention: RETENTION });

  const headings = screen.getAllByRole("heading").map((heading) => heading.textContent);
  expect(headings).toEqual([
    "Privacy policy",
    "Data we collect",
    "Purposes",
    "Retention",
    "Recipients",
    "Cookies",
    "Your rights",
  ]);
  expect(screen.queryByRole("cell", { name: "Logs" })).not.toBeInTheDocument();
  expect(screen.queryByText(/contact|complain/)).not.toBeInTheDocument();
  expect(document.body).not.toHaveTextContent(/undefined|null/);
});

it("says so if not every purpose has a legal basis", async () => {
  await renderPage({ legal_basis: { service: "Contract" }, retention: RETENTION });

  expect(getCell(/^Run your jobs/)).toHaveTextContent("Contract");
  expect(getCell("Statistics on the use of the chips")).toHaveTextContent("Not stated");
});

it("tells that a warning comes before an unused account is deleted", async () => {
  await renderPage({
    legal_basis: {},
    retention: { ...RETENTION, unused_account_days: 730 },
  });

  expect(getCell("Account")).toHaveTextContent("730 days after you were last active");
  expect(screen.getByText(/^We email you 30 days before/)).toBeVisible();
});

it("says how long the chips' computers keep things of their own, if they tell", async () => {
  const answer = { legal_basis: {}, retention: RETENTION };
  await renderPage(answer);
  expect(screen.getByText(/keep copies of your jobs for a time of their own\./)).toBeVisible();
  cleanup();

  const device_retention = { job_days: 14, past_booking_days: 365 };
  await renderPage({ ...answer, device_retention });
  expect(getCell("Bookings")).toHaveTextContent(/account, or 365 days after they end$/);
  expect(screen.getByText(/jobs for up to 14 days after they end\. If/)).toBeVisible();
  expect(screen.getByText(/deleted, we delete its data from the computer that ran it\./)).toBeVisible();
});

it("leads to the operator's own policy instead", async () => {
  const policy_url = "https://example.com/privacy";
  await renderPage({ ...OPERATOR, policy_url, retention: RETENTION });

  expect(screen.getByRole("link", { name: policy_url })).toHaveAttribute("href", policy_url);
  expect(screen.queryByRole("heading", { name: "Retention" })).not.toBeInTheDocument();
});

async function renderPage(answer: object) {
  fetch.mockResolvedValue(new Response(JSON.stringify({ device_retention: {}, ...answer })));
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter>
        <Suspense>
          <PrivacyPage />
        </Suspense>
      </MemoryRouter>
    </QueryClientProvider>,
  );
  await screen.findByRole("heading", { name: "Privacy policy" });
}

/** The cell beside the one with a name. */
function getCell(name: string | RegExp) {
  return screen.getByRole("cell", { name }).nextSibling;
}
