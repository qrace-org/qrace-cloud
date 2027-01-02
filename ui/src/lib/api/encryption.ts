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

import { queryOptions } from "@tanstack/react-query";
import { client } from "./client";
import type { components } from "./schema";

export type Encryption = components["schemas"]["Encryption"];
export type WaitingMember = components["schemas"]["WaitingMember"];

/** How a project is encrypted, and what one still has to do to open it. */
export function getEncryptionQuery(projectId: string) {
  return queryOptions({
    queryKey: ["encryption", projectId],
    queryFn: async () => {
      const params = { path: { id: projectId } };
      return (await client.GET("/projects/{id}/encryption", { params })).data!;
    },
  });
}

/** Gives a member what opens a project, once one has compared the code of their key with them. */
export async function confirmMember(
  projectId: string,
  userId: string,
  code: string,
) {
  await client.PUT("/projects/{id}/encryption/members/{user_id}", {
    params: { path: { id: projectId, user_id: userId } },
    body: { code },
  });
}

/** Takes what opens a project, once one has compared the code of its key with another member. */
export async function acceptKey(projectId: string, code: string) {
  await client.PUT("/projects/{id}/encryption/key", {
    params: { path: { id: projectId } },
    body: { code },
  });
}
