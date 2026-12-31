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
import { MemoryRouter } from "react-router-dom";
import { expect, it } from "vitest";
import { privacyQuery } from "@/lib/api/privacy";
import { Footer } from "../footer";

it("leads to the page with the privacy policy", () => {
  renderFooter({});

  expect(getLink()).toHaveAttribute("href", "/privacy");
});

it("leads to the operator's own privacy policy if there is one", () => {
  renderFooter({ policy_url: "https://example.com/privacy" });

  expect(getLink()).toHaveAttribute("href", "https://example.com/privacy");
});

function renderFooter(privacy: object) {
  const client = new QueryClient({
    defaultOptions: { queries: { staleTime: Infinity } },
  });
  client.setQueryData<object>(privacyQuery.queryKey, privacy);
  render(
    <QueryClientProvider client={client}>
      <MemoryRouter>
        <Footer />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

function getLink() {
  return screen.getByRole("link", { name: "Privacy policy" });
}
