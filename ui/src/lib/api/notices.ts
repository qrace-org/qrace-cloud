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


import { queryOptions } from "@tanstack/react-query";
import { client } from "./client";
import type { components } from "./schema";

// the most that the cloud gives at once
const LIMIT = 200;

export type Notice = components["schemas"]["Notice"];
export type NoticeKind = components["schemas"]["NoticeKind"];

/** What one was told, the newest first. The pages call it notifications, and announcements if everyone was told. */
export const noticesQuery = queryOptions({
  queryKey: ["notices"],
  queryFn: async () => {
    const { data } = await client.GET("/notices", {
      params: { query: { limit: LIMIT } },
    });
    return data!.data;
  },
});

/** Notes that one has read a notice. */
export async function markAsRead(id: string) {
  await client.POST("/notices/{id}/read", { params: { path: { id } } });
}

/** Notes that one has read all notices. */
export async function markAllAsRead() {
  await client.POST("/notices/read");
}

/** The kinds of notices that one gets no mail of. */
export const refusedMailQuery = queryOptions({
  queryKey: ["mail"],
  queryFn: async () => (await client.GET("/me/mail")).data!.refused,
});

/** Chooses all the kinds of notices that one gets no mail of. */
export async function refuseMail(refused: NoticeKind[]) {
  await client.PUT("/me/mail", { body: { refused } });
}
