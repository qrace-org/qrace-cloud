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
import { Download, FilePlus2, X } from "lucide-react";
import { type DragEvent, useState } from "react";
import { Link } from "react-router-dom";
import { IconButton } from "@/components/ui/button";
import { Question } from "@/components/ui/confirm-dialog";
import { ErrorText } from "@/components/ui/error-text";
import {
  createFile,
  deleteFile,
  deleteFolder,
  type FileList as List,
  getArchiveAddress,
  getFile,
  getFilesQuery,
  renameFile,
  renameFolder,
} from "@/lib/api/files";
import { saveAddress, saveText } from "@/lib/download";
import { addEnding, getName, makeTree } from "@/lib/paths";
import { formatBytes } from "@/lib/units";
import { makeRequestAddress } from "@/lib/wishes";
import { cn } from "@/lib/utils";
import { useRunPageStore } from "../run-page-state";
import { type Entry, FileTree } from "./file-tree";
import { PathPanel } from "./path-panel";
import { UploadButton } from "./upload-button";
import { type Refusal, useUpload } from "./use-upload";

/** The files of a project in their folders, with what can be done to them, and how much room is left. */
export function FileList({ projectId, list, activeId }: Props) {
  const queryClient = useQueryClient();
  const openFile = useRunPageStore(({ openFile }) => openFile);
  const [asked, setAsked] = useState<Asked>();
  const [isDropping, setIsDropping] = useState(false);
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

  const downloading = useMutation({
    mutationFn: async ({ fileId, path }: Entry) => {
      if (fileId) {
        const { content } = await getFile({ projectId, fileId });
        saveText(content, getName(path));
      } else {
        const name = `${getName(path) || "files"}.zip`;
        saveAddress(getArchiveAddress(projectId, path), name);
      }
    },
  });
  const uploading = useUpload(projectId);

  function handleDrop(event: DragEvent) {
    event.preventDefault();
    setIsDropping(false);
    uploading.mutate([...event.dataTransfer.files]);
  }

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
    <section
      aria-label="Files"
      className={cn(
        "flex h-full flex-col text-sm",
        isDropping &&
          "bg-accent outline-dashed outline-2 -outline-offset-4 outline-primary",
      )}
      onDragOver={(event) => {
        event.preventDefault();
        setIsDropping(true);
      }}
      onDragLeave={() => setIsDropping(false)}
      onDrop={handleDrop}
    >
      <div className="flex items-center gap-1 border-b py-1 pl-3 pr-1">
        <h2 className="mr-auto font-medium">Files</h2>
        <IconButton
          variant="ghost"
          className="h-7 w-7"
          Icon={FilePlus2}
          aria-label="New file"
          onClick={() => handleNew("")}
        />
        <UploadButton
          onUpload={uploading.mutate}
          isUploading={uploading.isPending}
        />
        <IconButton
          variant="ghost"
          className="h-7 w-7"
          Icon={Download}
          aria-label="Download all"
          disabled={list.files.length === 0}
          onClick={() => downloading.mutate({ path: "" })}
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
            onDownload={downloading.mutate}
            onDelete={(entry) => handleAsk({ action: "delete", entry })}
          />
        )}
      </div>
      {!!uploading.data?.length && (
        <Refusals refusals={uploading.data} onClose={uploading.reset} />
      )}
      <div className="px-3 empty:hidden">
        <ErrorText error={downloading.error} />
      </div>
      <p className="flex flex-wrap justify-between gap-x-2 border-t px-3 py-2 text-xs text-muted-foreground">
        {formatBytes(list.used_bytes)} of {formatBytes(list.max_bytes)}
        <Link
          to={makeRequestAddress("storage", projectId)}
          aria-label="Request storage"
          className="underline underline-offset-4 hover:text-foreground"
        >
          Request
        </Link>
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

/** The files that were not taken, each with the reason. */
function Refusals({ refusals, onClose }: RefusalsProps) {
  return (
    <div className="flex max-h-40 items-start gap-1 border-t pl-3 pr-1">
      <ul
        role="alert"
        className="max-h-40 grow overflow-y-auto py-2 text-destructive [overflow-wrap:anywhere]"
      >
        {refusals.map(({ name, reason }) => (
          <li key={name}>
            {name}: {reason}
          </li>
        ))}
      </ul>
      <IconButton
        variant="ghost"
        className="mt-1 h-6 w-6 shrink-0"
        Icon={X}
        tooltip="Close"
        aria-label="Close errors"
        onClick={onClose}
      />
    </div>
  );
}

interface RefusalsProps {
  refusals: Refusal[];
  onClose: () => void;
}

/** What is asked for. */
type Asked =
  | { action: "create"; start: string }
  | { action: "rename" | "delete"; entry: Entry };
