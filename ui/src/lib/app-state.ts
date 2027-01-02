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

import { create } from "zustand";
import { persist } from "zustand/middleware";

/** What this browser remembers, which is neither the cloud's nor in the address. */
interface AppState {
  /** The project that was chosen last, and by whom, as several people may use one browser. */
  choice?: { userId: string; projectId: string };
  chooseProject: (userId: string, projectId: string) => void;
  /** Whether the menu at the side shows words, and not only icons. */
  isMenuExpanded: boolean;
  toggleIsMenuExpanded: () => void;
  isDark: boolean;
  toggleIsDark: () => void;
}

export const useAppStore = create<AppState>()(
  persist(
    (set) => ({
      chooseProject: (userId, projectId) =>
        set({ choice: { userId, projectId } }),
      isMenuExpanded: true,
      toggleIsMenuExpanded: () =>
        set((state) => ({ isMenuExpanded: !state.isMenuExpanded })),
      isDark: false,
      toggleIsDark: () => set((state) => ({ isDark: !state.isDark })),
    }),
    { name: "app-state" },
  ),
);
