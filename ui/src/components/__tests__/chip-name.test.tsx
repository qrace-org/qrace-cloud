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

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { expect, it } from "vitest";
import { devicesQuery } from "@/lib/api/devices";
import { ChipName, ChipQuestion } from "../chip-name";

const BADGE = "Digital twin";

it("marks a twin that is among the chips", () => {
  renderName({ name: "loke-twin" });

  expect(screen.getByText(BADGE)).toBeVisible();
});

it("leaves a real chip without a badge", () => {
  renderName({ name: "loke" });

  expect(screen.getByText("loke")).toBeVisible();
  expect(screen.queryByText(BADGE)).not.toBeInTheDocument();
});

it("marks the twin of a job though the chip is deleted", () => {
  renderName({ name: "gone", twinOf: "loke" });

  expect(screen.getByText(BADGE)).toBeVisible();
});

it("leaves a job without a badge that ran before its chip was a twin", () => {
  renderName({ name: "loke-twin", twinOf: null });

  expect(screen.getByText("loke-twin")).toBeVisible();
  expect(screen.queryByText(BADGE)).not.toBeInTheDocument();
});

it("marks a twin in a question about it", () => {
  renderAmongChips(<ChipQuestion name="loke-twin" text="Delete chip “loke-twin”?" />);

  expect(screen.getByText(/^Delete chip “loke-twin”\?/)).toHaveTextContent(BADGE);
});

function renderName(props: { name: string; twinOf?: string | null }) {
  renderAmongChips(<ChipName {...props} />);
}

function renderAmongChips(element: ReactElement) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { staleTime: Infinity } },
  });
  queryClient.setQueryData(devicesQuery.queryKey, [
    { name: "loke" },
    { name: "loke-twin", twin_of: "loke" },
  ] as never);
  render(
    <QueryClientProvider client={queryClient}>
      {element}
    </QueryClientProvider>,
  );
}
