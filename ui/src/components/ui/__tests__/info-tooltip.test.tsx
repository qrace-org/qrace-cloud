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


import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import { InfoTooltip } from "../info-tooltip";

it.each([
  ["a finger", () => userEvent.pointer([{ keys: "[TouchA]", target: getIcon() }])],
  ["the mouse", () => userEvent.hover(getIcon())],
  ["the keyboard", () => userEvent.tab()],
])("opens by %s", async (_, open) => {
  render(<InfoTooltip label="T1">How long a qubit stays 1</InfoTooltip>);

  await open();

  expect(await screen.findByRole("tooltip")).toHaveTextContent("How long a qubit stays 1");
});

function getIcon() {
  return screen.getByRole("button", { name: "About T1" });
}
