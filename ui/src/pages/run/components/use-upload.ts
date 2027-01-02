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
import { CloudError } from "@/lib/api/client";
import {
  addBundle,
  BUNDLE_ENDING,
  createFile,
  getFilesQuery,
} from "@/lib/api/files";

/** A file that the cloud did not take. */
export interface Refusal {
  name: string;
  reason: string;
}

/**
 * Keeps files of one's computer in a project, also those in a git bundle. Those that are no circuits are refused one by one, and
 * the others kept.
 */
export function useUpload(projectId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (files: File[]) => {
      const refusals: Refusal[] = [];
      for (const file of files) {
        try {
          if (file.name.endsWith(BUNDLE_ENDING)) {
            const { refused } = await addBundle(projectId, file);
            for (const { path, detail, line } of refused) {
              refusals.push({ name: path, reason: describe(detail, line) });
            }
          } else {
            await createFile(projectId, file.name, await file.text());
          }
        } catch (error) {
          refusals.push({ name: file.name, reason: describeError(error) });
        }
      }
      return refusals;
    },
    onSettled: () => queryClient.invalidateQueries(getFilesQuery(projectId)),
  });
}

function describeError(error: unknown): string {
  const { message } = error as Error;
  const line = error instanceof CloudError ? error.line : undefined;
  return describe(message, line);
}

function describe(reason: string, line?: number | null): string {
  return line ? `line ${line}: ${reason}` : reason;
}
