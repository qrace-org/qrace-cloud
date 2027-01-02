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
import {
  useInfiniteQuery,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { ChevronDown, ChevronRight, Save } from "lucide-react";
import { useState } from "react";
import { Button, IconButton } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { RelativeTime } from "@/components/ui/relative-time";
import {
  createVersion,
  type FileAddress,
  getVersionsQuery,
} from "@/lib/api/files";
import { saveContent } from "@/lib/shared-file/content";
import { useRunPageStore } from "../run-page-state";
import { VersionDialog } from "./version-dialog";
import { VersionPanel } from "./version-panel";

/** The versions of the file in front, the newest first. One that is chosen is compared with what the file is now. */
export function History({
  address,
  getView,
  isSaving,
  onIsSavingChange,
}: Props) {
  const queryClient = useQueryClient();
  const { isHistoryShown, toggleHistory } = useRunPageStore();
  const [chosenId, setChosenId] = useState<string>();
  const query = getVersionsQuery(address);
  const versions = useInfiniteQuery({ ...query, enabled: isHistoryShown });
  const saving = useMutation({
    mutationFn: async (message: string) => {
      const view = getView();
      if (view) await saveContent(view);
      await createVersion(address, message);
    },
    onSuccess: async () => {
      onIsSavingChange(false);
      await queryClient.invalidateQueries({
        queryKey: ["files", address.projectId],
      });
    },
  });

  function handleOpenChange(isOpen: boolean) {
    saving.reset();
    onIsSavingChange(isOpen);
  }

  return (
    <section aria-label="History" className="flex min-h-0 flex-col text-sm">
      <div className="flex items-center gap-1 border-b py-1 pl-2 pr-1">
        <button
          type="button"
          aria-expanded={isHistoryShown}
          className="flex grow items-center gap-1 rounded-sm font-medium focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          onClick={toggleHistory}
        >
          {isHistoryShown ? (
            <ChevronDown className="h-4 w-4" aria-hidden />
          ) : (
            <ChevronRight className="h-4 w-4" aria-hidden />
          )}
          History
        </button>
        <IconButton
          variant="ghost"
          className="h-7 w-7"
          Icon={Save}
          aria-label="Save version"
          onClick={() => handleOpenChange(true)}
        />
      </div>
      {isHistoryShown && (
        <div className="min-h-0 grow overflow-y-auto">
          <ErrorText error={versions.error} />
          {versions.data?.length === 0 && (
            <p className="px-3 py-2 text-muted-foreground">No versions</p>
          )}
          <ul>
            {versions.data?.map(({ id, message, author, created_at }) => (
              <li key={id}>
                <button
                  type="button"
                  className="grid w-full gap-0.5 px-3 py-1.5 text-left hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
                  onClick={() => setChosenId(id)}
                >
                  <span className="truncate">
                    {message || <RelativeTime time={created_at} />}
                  </span>
                  <span className="truncate text-xs text-muted-foreground">
                    {message && (
                      <>
                        <RelativeTime time={created_at} />
                        {author && " · "}
                      </>
                    )}
                    {author}
                  </span>
                </button>
              </li>
            ))}
          </ul>
          {versions.hasNextPage && (
            <Button
              variant="ghost"
              className="w-full"
              disabled={versions.isFetching}
              onClick={() => versions.fetchNextPage()}
            >
              More
            </Button>
          )}
        </div>
      )}
      {isSaving && (
        <VersionPanel
          onSubmit={saving.mutate}
          isPending={saving.isPending}
          error={saving.error}
          onClose={() => handleOpenChange(false)}
        />
      )}
      {chosenId && (
        <VersionDialog
          address={address}
          versionId={chosenId}
          getView={getView}
          onClose={() => setChosenId(undefined)}
        />
      )}
    </section>
  );
}

interface Props {
  address: FileAddress;
  /** Gets the editor of the file, once it is there. */
  getView: () => EditorView | undefined;
  /** Whether one is asked for the message of a new version. */
  isSaving: boolean;
  onIsSavingChange: (isSaving: boolean) => void;
}
