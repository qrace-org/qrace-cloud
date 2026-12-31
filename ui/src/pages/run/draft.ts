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

import type { Run } from "@/lib/api/jobs";
import { BELL_CIRCUIT } from "@/lib/qasm/language";

/** What the form has at first. Without a chip, the page chooses one. */
export const FIRST_DRAFT: Run = {
  chip: "",
  name: "bell",
  qasm: BELL_CIRCUIT,
  shots: 1024,
};

let draft = FIRST_DRAFT;

/** Keeps what one was writing while one looks at other pages, until the tab is closed. */
export function saveDraft(run: Run) {
  draft = run;
}

/** Gets what one was writing. */
export function getDraft(): Run {
  return draft;
}
