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
import { expect, it } from "vitest";
import { RelativeTime } from "../relative-time";

it("says how long ago a time was", () => {
  const hourAgo = new Date(Date.now() - 60 * 60 * 1000).toISOString();

  render(<RelativeTime time={hourAgo} />);

  expect(screen.getByText("1 h ago")).toHaveAttribute("datetime", hourAgo);
});

it("begins with a capital where it stands alone", () => {
  const now = new Date().toISOString();

  render(
    <>
      <RelativeTime time={now} />
      <p>
        Calibrated <RelativeTime time={now} isInText />
      </p>
    </>,
  );

  expect(screen.getByText("Just now")).toBeVisible();
  expect(screen.getByText("just now")).toBeVisible();
});

it("shows nothing for a time that cannot be read", () => {
  const { container } = render(<RelativeTime time="yesterday" />);

  expect(container).toBeEmptyDOMElement();
});
