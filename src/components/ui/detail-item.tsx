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


import type { PropsWithChildren } from "react";
import { Explanation } from "@/components/ui/explanation";

/** A line of a list `<dl>`, with a label and what it is. */
export function DetailItem({
  label,
  explanation,
  children,
}: PropsWithChildren<Props>) {
  return (
    <div className="flex flex-wrap justify-between gap-x-4">
      <dt className="text-muted-foreground">
        {label}
        {explanation && (
          <>
            {" "}
            <Explanation word={label} text={explanation} />
          </>
        )}
      </dt>
      <dd>{children}</dd>
    </div>
  );
}

interface Props {
  label: string;
  /** What the label means, for those who do not know the word. */
  explanation?: string;
}
