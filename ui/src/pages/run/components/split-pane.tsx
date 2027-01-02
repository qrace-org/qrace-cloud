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

import { ArrowLeft, X } from "lucide-react";
import { type ReactNode, useId } from "react";
import { IconButton } from "@/components/ui/button";
import { useRunPageStore } from "../run-page-state";

/** What is beside the editor, with its name above it. Closed, it gives the focus to what opens it again. */
export function SplitPane({ title, openerId, onBack, children }: Props) {
  const setSplitView = useRunPageStore(({ setSplitView }) => setSplitView);
  const titleId = useId();

  return (
    <section aria-labelledby={titleId} className="flex h-full flex-col">
      <div className="flex shrink-0 items-center border-b bg-muted/40 px-3 py-1">
        {onBack && (
          <IconButton
            variant="ghost"
            className="mr-1 h-7 w-7"
            Icon={ArrowLeft}
            tooltip="Back"
            aria-label="Back"
            onClick={onBack}
          />
        )}
        <h2 id={titleId} className="mr-auto text-sm font-medium">
          {title}
        </h2>
        <IconButton
          variant="ghost"
          className="h-7 w-7"
          Icon={X}
          tooltip="Close"
          aria-label={`Close ${title.toLowerCase()}`}
          onClick={() => {
            setSplitView(null);
            document.getElementById(openerId)?.focus();
          }}
        />
      </div>
      {children}
    </section>
  );
}

interface Props {
  title: string;
  /** The id of the button that shows it. */
  openerId: string;
  /** Leads back from a part of it, if one is open. */
  onBack?: () => void;
  children: ReactNode;
}
