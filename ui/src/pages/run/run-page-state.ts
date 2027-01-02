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

import { create } from "zustand";
import { persist } from "zustand/middleware";

/** What may be beside the editor. */
export type SplitView = "circuit" | "tutorials";
export type PanelTab = "results" | "jobs" | "calibration";

/** The files that are open in a project, by their ids, and which of them is in front. */
interface OpenFiles {
  ids: string[];
  activeId?: string;
}

/** How one left the Run page, which this browser remembers. */
interface RunPageState {
  openFiles: Record<string, OpenFiles>;
  /** Opens a file, or brings it to the front if it is open, also if the panel had the place of the editor. */
  openFile: (projectId: string, fileId: string) => void;
  /** Closes a file. If it was in front, the one beside it comes there. */
  closeFile: (projectId: string, fileId: string) => void;
  chip: string;
  /** Null if what was typed is no number. */
  shots: number | null;
  setRun: (run: { chip: string; shots: number }) => void;
  isSideShown: boolean;
  toggleSide: () => void;
  isHistoryShown: boolean;
  toggleHistory: () => void;
  /** What is beside the editor, if anything is. */
  splitView: SplitView | null;
  /** Shows something beside the editor, also if the panel had their place, or nothing. */
  setSplitView: (view: SplitView | null) => void;
  /** The tutorial that is open, by its folder. Without one, there is the list of them. */
  tutorialId: string | null;
  setTutorialId: (id: string | null) => void;
  isPanelShown: boolean;
  togglePanel: () => void;
  isPanelRight: boolean;
  movePanel: () => void;
  /** Whether the panel has the place of the editor as well. */
  isPanelFull: boolean;
  setIsPanelFull: (isPanelFull: boolean) => void;
  panelTab: PanelTab;
  /** Shows a part of the panel, also if the panel was closed. */
  showInPanel: (tab: PanelTab) => void;
}

const NO_FILES: OpenFiles = { ids: [] };

export const useRunPageStore = create<RunPageState>()(
  persist(
    (set) => ({
      openFiles: {},
      openFile: (projectId, fileId) =>
        set(({ openFiles }) => {
          const { ids } = openFiles[projectId] ?? NO_FILES;
          const isOpen = ids.includes(fileId);
          const opened = {
            ids: isOpen ? ids : [...ids, fileId],
            activeId: fileId,
          };
          return {
            openFiles: { ...openFiles, [projectId]: opened },
            isPanelFull: false,
          };
        }),
      closeFile: (projectId, fileId) =>
        set(({ openFiles }) => {
          const { ids, activeId } = openFiles[projectId] ?? NO_FILES;
          const place = ids.indexOf(fileId);
          const left = ids.filter((id) => id !== fileId);
          const beside = left[Math.min(place, left.length - 1)];
          const remaining = {
            ids: left,
            activeId: activeId === fileId ? beside : activeId,
          };
          return { openFiles: { ...openFiles, [projectId]: remaining } };
        }),
      chip: "",
      shots: 1024,
      setRun: (run) => set(run),
      isSideShown: true,
      toggleSide: () => set((state) => ({ isSideShown: !state.isSideShown })),
      isHistoryShown: true,
      toggleHistory: () =>
        set((state) => ({ isHistoryShown: !state.isHistoryShown })),
      splitView: null,
      setSplitView: (splitView) =>
        set((state) => ({
          splitView,
          isPanelFull: state.isPanelFull && !splitView,
        })),
      tutorialId: null,
      setTutorialId: (tutorialId) => set({ tutorialId }),
      isPanelShown: true,
      togglePanel: () =>
        set((state) => ({
          isPanelShown: !state.isPanelShown,
          isPanelFull: false,
        })),
      isPanelRight: false,
      movePanel: () => set((state) => ({ isPanelRight: !state.isPanelRight })),
      isPanelFull: false,
      setIsPanelFull: (isPanelFull) => set({ isPanelFull }),
      panelTab: "results",
      showInPanel: (panelTab) => set({ panelTab, isPanelShown: true }),
    }),
    { name: "run-page" },
  ),
);

/** Finds the open files of a project, by their ids, and the one in front. */
export function useOpenFiles(projectId: string): OpenFiles {
  return useRunPageStore((state) => state.openFiles[projectId] ?? NO_FILES);
}
