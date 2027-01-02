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

import { BookOpen } from "lucide-react";
import { useRunPageStore } from "../run-page-state";

/** A link that shows the tutorials beside the editor, or hides them. */
export function TutorialsButton() {
  const { splitView, setSplitView } = useRunPageStore();
  const isShown = splitView === "tutorials";
  return (
    <button
      type="button"
      id="show-tutorials"
      aria-pressed={isShown}
      onClick={() => setSplitView(isShown ? null : "tutorials")}
      className="flex shrink-0 items-center gap-1.5 px-3 py-2 text-sm text-muted-foreground underline-offset-4 hover:text-foreground hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring aria-pressed:text-foreground"
    >
      <BookOpen className="h-4 w-4" />
      Tutorials
    </button>
  );
}
