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

import { expect, it } from "vitest";
import { useAppStore } from "../app-state";

it("keeps the project, the menu and the theme in storage", () => {
  const { chooseProject, toggleIsDark, toggleIsMenuExpanded } =
    useAppStore.getState();

  chooseProject("user-1", "project-1");
  toggleIsDark();
  toggleIsMenuExpanded();

  const stored = JSON.parse(localStorage.getItem("app-state")!);
  expect(stored.state).toEqual({
    choice: { userId: "user-1", projectId: "project-1" },
    isDark: true,
    isMenuExpanded: false,
  });
});
