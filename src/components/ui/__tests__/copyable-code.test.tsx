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
import { expect, it, vi } from "vitest";
import { CopyableCode } from "../copyable-code";

it("says that it has copied", async () => {
  const onCopy = vi.fn();
  // user-event has a clipboard of its own
  const user = userEvent.setup();
  render(<CopyableCode label="Your token" code="abc" onCopy={onCopy} />);

  await user.click(screen.getByRole("button", { name: "Copy: Your token" }));

  expect(await navigator.clipboard.readText()).toBe("abc");
  expect(screen.getByRole("status")).toHaveTextContent("Copied");
  expect(onCopy).toHaveBeenCalledOnce();
});

it("says that the browser refuses to copy", async () => {
  const onCopy = vi.fn();
  const user = userEvent.setup();
  vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error());
  render(<CopyableCode label="Your token" code="abc" onCopy={onCopy} />);

  await user.click(screen.getByRole("button", { name: "Copy: Your token" }));

  expect(screen.getByRole("status")).toHaveTextContent("did not allow it");
  expect(onCopy).not.toHaveBeenCalled();
});
