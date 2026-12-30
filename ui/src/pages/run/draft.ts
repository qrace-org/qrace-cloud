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
import type { Run } from "@/lib/api/jobs";
import { BELL_CIRCUIT } from "@/lib/qasm/language";

/** The circuit that one writes. It stays while one looks at other pages, and is forgotten with the tab. */
interface DraftState {
  /** Without a chip until one is chosen. */
  draft: Omit<Run, "chip"> & { chip?: string };
  changeDraft: (change: Partial<Run>) => void;
}

export const useDraft = create<DraftState>()((set) => ({
  draft: { name: "bell", qasm: BELL_CIRCUIT, shots: 1024 },
  changeDraft: (change) =>
    set(({ draft }) => ({ draft: { ...draft, ...change } })),
}));
