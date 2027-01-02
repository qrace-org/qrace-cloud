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
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { ErrorText } from "@/components/ui/error-text";
import { RelativeTime } from "@/components/ui/relative-time";
import {
  createVersion,
  deleteVersion,
  type FileAddress,
  getVersionQuery,
} from "@/lib/api/files";
import { saveContent } from "@/lib/shared-file/content";
import { Comparison } from "./comparison";

// He restores my soul. He guides me in the paths of righteousness for his name's sake. (Psalm 23:3)
/** Shows a version beside what the file is now, and restores or deletes it. */
export function VersionDialog({ address, versionId, getView, onClose }: Props) {
  const queryClient = useQueryClient();
  const { data: version, error } = useQuery(
    getVersionQuery(address, versionId),
  );
  const refresh = () =>
    queryClient.invalidateQueries({ queryKey: ["files", address.projectId] });
  const restoring = useMutation({
    mutationFn: async (content: string) => {
      const view = getView()!;
      // so that what is there now is not lost
      await saveContent(view);
      await createVersion(address);
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: content },
      });
      await saveContent(view);
    },
    onSuccess: async () => {
      onClose();
      await refresh();
    },
  });

  async function handleDelete() {
    await deleteVersion(address, versionId);
    onClose();
    await refresh();
  }

  return (
    <Dialog open onOpenChange={onClose}>
      <DialogContent
        aria-describedby={undefined}
        className="flex h-[85dvh] max-w-6xl flex-col"
      >
        <DialogHeader>
          <DialogTitle className="leading-snug [overflow-wrap:anywhere]">
            {version?.message || "Version"}
          </DialogTitle>
        </DialogHeader>
        <ErrorText error={error ?? restoring.error} />
        {version && (
          <>
            <div className="grid grid-cols-2 gap-4 text-sm text-muted-foreground">
              <p className="truncate">
                <RelativeTime time={version.created_at} />
                {version.author && ` · ${version.author}`}
              </p>
              <p>Now</p>
            </div>
            <Comparison
              before={version.content}
              after={getView()?.state.doc.toString() ?? ""}
            />
            <DialogFooter className="gap-2">
              <ConfirmDialog
                trigger={<Button variant="destructive-outline">Delete</Button>}
                title="Delete this version?"
                description="The file stays as it is."
                confirmText="Delete"
                isDestructive
                onConfirm={handleDelete}
              />
              <Button
                disabled={restoring.isPending}
                onClick={() => restoring.mutate(version.content)}
              >
                Restore
              </Button>
            </DialogFooter>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}

interface Props {
  address: FileAddress;
  versionId: string;
  /** Gets the editor of the file. */
  getView: () => EditorView | undefined;
  onClose: () => void;
}
