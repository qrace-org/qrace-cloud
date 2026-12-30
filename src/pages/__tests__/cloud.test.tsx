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
import { expect, it, vi } from "vitest";
import { CloudPage } from "../cloud";

// the client takes `fetch` when it is imported
const fetch = vi.hoisted(() => {
  const fetch = vi.fn<(request: Request) => Promise<Response>>();
  vi.stubGlobal("fetch", fetch);
  return fetch;
});

it("shows the version of the cloud", async () => {
  answer(200, { status: "ok", version: "2027.1.0" });

  renderPage();

  expect(await screen.findByText("Version 2027.1.0")).toBeVisible();
  const [request] = fetch.mock.lastCall!;
  expect(new URL(request.url).pathname).toBe("/api/v1/health");
});

it("shows what is wrong", async () => {
  answer(500, { detail: "the database does not answer" });

  renderPage();

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "the database does not answer",
  );
});

it("shows the status of an answer that is not the cloud's", async () => {
  answer(502, "<h1>Bad gateway</h1>");

  renderPage();

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "the cloud answered 502",
  );
});

/** Has the cloud answer with the status and body. */
function answer(status: number, body: unknown) {
  const text = typeof body === "string" ? body : JSON.stringify(body);
  fetch.mockResolvedValue(new Response(text, { status }));
}

function renderPage() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  render(
    <QueryClientProvider client={queryClient}>
      <CloudPage />
    </QueryClientProvider>,
  );
}
