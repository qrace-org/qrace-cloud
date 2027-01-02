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

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { createFile, getFilesQuery } from "@/lib/api/files";
import { findFreePath } from "@/lib/paths";
import { useRunPageStore } from "../run-page-state";

/** Keeps a circuit as a new file of a project, in place of none that is there, and opens it. */
export function useNewFile(projectId: string) {
  const queryClient = useQueryClient();
  const openFile = useRunPageStore(({ openFile }) => openFile);
  return useMutation({
    mutationFn: async ({ path, qasm }: { path: string; qasm: string }) => {
      const { files } = await queryClient.fetchQuery(getFilesQuery(projectId));
      return createFile(projectId, findFreePath(path, files), qasm);
    },
    onSuccess: async ({ id }) => {
      await queryClient.invalidateQueries(getFilesQuery(projectId));
      openFile(projectId, id);
    },
  });
}
