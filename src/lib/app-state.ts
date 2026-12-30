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
  /** The project that one chose last. */
  projectId?: string;
  setProjectId: (projectId: string) => void;
  forgetProject: () => void;
  isDark: boolean;
  toggleIsDark: () => void;
}

export const useAppStore = create<AppState>()(
  persist(
    (set) => ({
      setProjectId: (projectId) => set({ projectId }),
      forgetProject: () => set({ projectId: undefined }),
      isDark: false,
      toggleIsDark: () => set((state) => ({ isDark: !state.isDark })),
    }),
    { name: "app-state" },
  ),
);
