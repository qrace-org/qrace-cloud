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
export type LostProject = components["schemas"]["LostProject"];

/** A chip that has another computer than when a project last sent it a job, which then gets none until a member accepts that. */
export class ChangedComputerError extends Error {
  constructor(
    readonly chip: string,
    /** Of the key of its runner now. */
    readonly fingerprint: string,
  ) {
    super(`${chip} has another computer`);
  }
}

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

/** Encrypts a project with all that is in it, or stores it in the clear again. Only its owner may. */
export async function setEncryption(projectId: string, is_encrypted: boolean) {
  await client.PUT("/projects/{id}/encryption", {
    params: { path: { id: projectId } },
    body: { is_encrypted },
  });
}

/** The encrypted projects that only oneself can open. */
export const lostProjectsQuery = queryOptions({
  queryKey: ["lost-projects"],
  queryFn: async () => (await client.GET("/me/lost-projects")).data!,
});

/** The encrypted projects that only another user can open, whose members lose them with that user. Only administrators may ask. */
export function getLostProjectsQuery(userId: string) {
  return queryOptions({
    queryKey: ["lost-projects", userId],
    queryFn: async () => {
      const params = { path: { id: userId } };
      return (await client.GET("/users/{id}/lost-projects", { params })).data!;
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

/**
 * Makes sure that a chip has the computer that the members of an encrypted project know.
 *
 * @throws ChangedComputerError if it has another one
 */
export async function checkComputer(projectId: string, chip: string) {
  const { data } = await client.GET("/projects/{id}/encryption", {
    params: { path: { id: projectId } },
  });
  const changed = data!.changed_devices.find(({ device }) => device === chip);
  if (changed) throw new ChangedComputerError(chip, changed.fingerprint);
}

/** Has a project send its jobs to the computer that a chip has now. */
export async function acceptComputer(
  projectId: string,
  { chip, fingerprint }: ChangedComputerError,
) {
  await client.PUT("/projects/{id}/encryption/devices/{device}", {
    params: { path: { id: projectId, device: chip } },
    body: { fingerprint },
  });
}
