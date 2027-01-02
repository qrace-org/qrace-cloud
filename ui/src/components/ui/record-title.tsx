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


import type { ReactNode } from "react";
import { SheetTitle } from "@/components/ui/sheet";

/** The title of a panel that shows something with a name that somebody gave it. What it is stands above. */
export function RecordTitle({ kind, name }: Props) {
  return (
    <SheetTitle className="pr-6 [overflow-wrap:anywhere]">
      <span className="block font-sans text-xs font-normal text-muted-foreground">
        {kind}
      </span>{" "}
      {name}
    </SheetTitle>
  );
}

interface Props {
  /** What it is, as "Project". */
  kind: string;
  name: ReactNode;
}
