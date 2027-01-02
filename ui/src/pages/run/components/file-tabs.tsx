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

import { X } from "lucide-react";
import type { KeyboardEvent } from "react";
import { IconButton } from "@/components/ui/button";
import type { ProjectFile } from "@/lib/api/files";
import { getName } from "@/lib/paths";
import { cn } from "@/lib/utils";
import { useRunPageStore } from "../run-page-state";

/** A tab for each open file. One that is not saved yet has a dot. */
export function FileTabs({ projectId, files, activeId, unsavedIds }: Props) {
  const { openFile, closeFile } = useRunPageStore();

  function handleKey({ key, currentTarget }: KeyboardEvent) {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[key];
    if (!step) return;
    const place = files.findIndex(({ id }) => id === activeId);
    const next = files[(place + step + files.length) % files.length];
    openFile(projectId, next.id);
    currentTarget.querySelector<HTMLElement>(`#tab-${next.id}`)?.focus();
  }

  return (
    <div
      role="tablist"
      aria-label="Open files"
      className="flex shrink-0 overflow-x-auto border-b bg-muted/40"
      onKeyDown={handleKey}
    >
      {files.map(({ id, path }) => {
        const isActive = id === activeId;
        const name = getName(path);
        return (
          <div
            key={id}
            role="presentation"
            className={cn(
              "flex shrink-0 items-center gap-1 border-r pr-1 text-sm",
              isActive
                ? "bg-card text-foreground shadow-[inset_0_2px_0_hsl(var(--primary))]"
                : "text-muted-foreground",
            )}
          >
            <button
              type="button"
              role="tab"
              id={`tab-${id}`}
              aria-selected={isActive}
              aria-controls={`file-${id}`}
              tabIndex={isActive ? 0 : -1}
              title={path}
              className="flex items-center gap-2 py-2 pl-3 pr-1 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
              onClick={() => openFile(projectId, id)}
            >
              {name}
              {unsavedIds.includes(id) && (
                <span
                  role="img"
                  aria-label="Not saved"
                  className="h-2 w-2 rounded-full bg-foreground/60"
                />
              )}
            </button>
            <IconButton
              variant="ghost"
              className="h-6 w-6"
              iconClassName="h-3.5 w-3.5"
              Icon={X}
              tooltip="Close"
              aria-label={`Close ${name}`}
              onClick={() => closeFile(projectId, id)}
            />
          </div>
        );
      })}
    </div>
  );
}

interface Props {
  projectId: string;
  files: ProjectFile[];
  activeId: string;
  /** Those with something that the cloud has not yet. */
  unsavedIds: string[];
}
