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

import type { EditorView } from "@codemirror/view";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import type { Device } from "@/lib/api/devices";
import { createFile, getFilesQuery, type ProjectFile } from "@/lib/api/files";
import { findFreePath } from "@/lib/paths";
import { BELL_CIRCUIT } from "@/lib/qasm/language";
import { dismissUnsaved, type SaveState } from "@/lib/shared-file/content";
import { cn } from "@/lib/utils";
import { useRunPageStore } from "../run-page-state";
import { FileEditor } from "./file-editor";
import { FileTabs } from "./file-tabs";
import { StorageWarning } from "./storage-warning";

/** The open files as tabs, with the editor of the one in front. The others keep theirs, with what can be undone in it. */
export function EditorArea({
  projectId,
  files,
  activeFile,
  isStorageFull,
  chip,
  getView,
  onView,
  onRun,
  onSave,
  failure,
}: Props) {
  const [states, setStates] = useState<Record<string, SaveState>>({});
  const unsaved = files.filter(({ id }) => states[id]?.isSaved === false);

  if (!activeFile) return <NoFile projectId={projectId} />;
  const failed = failure?.fileId === activeFile.id ? failure.error : null;

  return (
    <div className="flex h-full flex-col">
      <FileTabs
        projectId={projectId}
        files={files}
        activeId={activeFile.id}
        unsavedIds={unsaved.map(({ id }) => id)}
        failedIds={unsaved
          .filter(({ id }) => states[id].error)
          .map(({ id }) => id)}
        onDiscard={(id) => dismissUnsaved(getView(id)!)}
      />
      {isStorageFull && <StorageWarning projectId={projectId} />}
      {files.map(({ id, path }) => (
        <div
          key={id}
          id={`file-${id}`}
          role="tabpanel"
          aria-label={path}
          className={cn("min-h-0 grow", id !== activeFile.id && "hidden")}
        >
          <FileEditor
            address={{ projectId, fileId: id }}
            path={path}
            isShown={id === activeFile.id}
            chip={chip}
            onView={(view) => onView(id, view)}
            onState={(state) =>
              setStates((states) => ({ ...states, [id]: state }))
            }
            onRun={onRun}
            onSave={onSave}
            failure={failure?.fileId === id ? failure.error : null}
          />
        </div>
      ))}
      <div className="grid gap-1 px-3 empty:hidden [&>*]:py-2">
        <ErrorText error={states[activeFile.id]?.error ?? null} />
        <ErrorText error={failed} />
      </div>
    </div>
  );
}

interface Props {
  projectId: string;
  files: ProjectFile[];
  /** The one in front. Without it, none is open. */
  activeFile?: ProjectFile;
  /** Whether there is no room for another version of it. */
  isStorageFull: boolean;
  /** The chip that is chosen, whose qubits the editor offers. */
  chip?: Device;
  /** Gives the editor of a file that is open. */
  getView: (fileId: string) => EditorView | undefined;
  /** Gets the editor of each file, and null once it is closed. */
  onView: (fileId: string, view: EditorView | null) => void;
  onRun: () => void;
  /** Called when one wants a version of the file in front. */
  onSave: () => void;
  /** Why a file did not run, if the last one did not. */
  failure: { fileId: string; error: Error } | null;
}

/** What is there while no file is open: for a project that has none, a circuit to begin with. */
function NoFile({ projectId }: { projectId: string }) {
  const queryClient = useQueryClient();
  const openFile = useRunPageStore(({ openFile }) => openFile);
  const creation = useMutation({
    mutationFn: async () => {
      const { files } = await queryClient.fetchQuery(getFilesQuery(projectId));
      return createFile(projectId, findFreePath("bell", files), BELL_CIRCUIT);
    },
    onSuccess: async ({ id }) => {
      await queryClient.invalidateQueries(getFilesQuery(projectId));
      openFile(projectId, id);
    },
  });

  return (
    <div className="grid h-full place-content-center justify-items-center gap-4 p-6 text-sm text-muted-foreground">
      <p>No file open</p>
      <Button
        variant="outline"
        onClick={() => creation.mutate()}
        disabled={creation.isPending}
      >
        Example
      </Button>
      <ErrorText error={creation.error} />
    </div>
  );
}
