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

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { FilePlus2 } from "lucide-react";
import { useState } from "react";
import { IconButton } from "@/components/ui/button";
import { Question } from "@/components/ui/confirm-dialog";
import {
  createFile,
  deleteFile,
  deleteFolder,
  type FileList as List,
  getFilesQuery,
  renameFile,
  renameFolder,
} from "@/lib/api/files";
import { addEnding, makeTree } from "@/lib/paths";
import { formatBytes } from "@/lib/units";
import { useRunPageStore } from "../run-page-state";
import { type Entry, FileTree } from "./file-tree";
import { PathPanel } from "./path-panel";

/** The files of a project in their folders, with what can be done to them, and how much room is left. */
export function FileList({ projectId, list, activeId }: Props) {
  const queryClient = useQueryClient();
  const openFile = useRunPageStore(({ openFile }) => openFile);
  const [asked, setAsked] = useState<Asked>();
  const refresh = () => queryClient.invalidateQueries(getFilesQuery(projectId));

  const creation = useMutation({
    mutationFn: (path: string) => createFile(projectId, addEnding(path)),
    onSuccess: async ({ id }) => {
      await refresh();
      openFile(projectId, id);
      setAsked(undefined);
    },
  });
  const renaming = useMutation({
    mutationFn: ({ entry, path }: { entry: Entry; path: string }) =>
      entry.fileId
        ? renameFile({ projectId, fileId: entry.fileId }, addEnding(path))
        : renameFolder(projectId, entry.path, path),
    onSuccess: async () => {
      await refresh();
      setAsked(undefined);
    },
  });

  async function handleDelete({ fileId, path }: Entry) {
    if (fileId) await deleteFile({ projectId, fileId });
    else await deleteFolder(projectId, path);
    await refresh();
  }

  function handleAsk(asked: Asked) {
    creation.reset();
    renaming.reset();
    setAsked(asked);
  }

  const close = () => setAsked(undefined);
  const handleNew = (folder: string) =>
    handleAsk({ action: "create", start: folder && `${folder}/` });

  return (
    <section aria-label="Files" className="flex h-full flex-col text-sm">
      <div className="flex items-center justify-between gap-1 border-b py-1 pl-3 pr-1">
        <h2 className="font-medium">Files</h2>
        <IconButton
          variant="ghost"
          className="h-7 w-7"
          Icon={FilePlus2}
          aria-label="New file"
          onClick={() => handleNew("")}
        />
      </div>
      <div className="min-h-0 grow overflow-y-auto py-1">
        {list.files.length === 0 ? (
          <p className="px-3 py-2 text-muted-foreground">No files</p>
        ) : (
          <FileTree
            tree={makeTree(list.files)}
            activeId={activeId}
            onOpen={(id) => openFile(projectId, id)}
            onNew={handleNew}
            onRename={(entry) => handleAsk({ action: "rename", entry })}
            onDelete={(entry) => handleAsk({ action: "delete", entry })}
          />
        )}
      </div>
      <p className="border-t px-3 py-2 text-xs text-muted-foreground">
        {formatBytes(list.used_bytes)} of {formatBytes(list.max_bytes)}
      </p>

      {asked?.action === "create" && (
        <PathPanel
          title="New file"
          confirmText="Create"
          start={asked.start}
          onSubmit={creation.mutate}
          isPending={creation.isPending}
          error={creation.error}
          onClose={close}
        />
      )}
      {asked?.action === "rename" && (
        <PathPanel
          title={`Rename “${asked.entry.path}”`}
          confirmText="Rename"
          start={asked.entry.path}
          onSubmit={(path) => renaming.mutate({ entry: asked.entry, path })}
          isPending={renaming.isPending}
          error={renaming.error}
          onClose={close}
        />
      )}
      {asked?.action === "delete" && (
        <Question
          isOpen
          onOpenChange={close}
          title={`Delete “${asked.entry.path}”?`}
          description={
            asked.entry.fileId
              ? "It is deleted for all members of the project."
              : "The files in it are deleted for all members of the project."
          }
          confirmText="Delete"
          isDestructive
          onConfirm={() => handleDelete(asked.entry)}
        />
      )}
    </section>
  );
}

interface Props {
  projectId: string;
  list: List;
  activeId?: string;
}

/** What is asked for. */
type Asked =
  | { action: "create"; start: string }
  | { action: "rename" | "delete"; entry: Entry };
