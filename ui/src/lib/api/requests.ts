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

export type Request = components["schemas"]["Request"];
export type NewRequest = components["schemas"]["NewRequest"];
export type WishKind = NewRequest["wish"]["kind"];

const STATUSES = {
  pending: "pending",
  granted: "approved",
  declined: "rejected",
  withdrawn: "cancelled",
} as const;

/** The requests that one made, the newest first. */
export const requestsQuery = queryOptions({
  queryKey: ["requests"],
  queryFn: async () => {
    const { data } = await client.GET("/requests", {
      params: { query: { limit: LIMIT } },
    });
    return data!.data;
  },
});

/** A request that one made or may decide on, as it is now. */
export function getRequestQuery(id: string) {
  return queryOptions({
    queryKey: ["requests", id],
    queryFn: async () => {
      const { data } = await client.GET("/requests/{id}", {
        params: { path: { id } },
      });
      return data!;
    },
  });
}

/** The requests that wait for one's word, those that have waited longest first. */
export const pendingRequestsQuery = queryOptions({
  queryKey: ["requests", "pending"],
  queryFn: async () => {
    const { data } = await client.GET("/requests", {
      params: { query: { to_decide: true, status: "pending", limit: LIMIT } },
    });
    return data!.data.reverse();
  },
});

/** The requests that one might have decided on and that are decided, by oneself or by others, the newest first. */
export const resolvedRequestsQuery = queryOptions({
  queryKey: ["requests", "resolved"],
  queryFn: async () => {
    const { data } = await client.GET("/requests", {
      params: { query: { to_decide: true, limit: LIMIT } },
    });
    return data!.data.filter(
      ({ status }) => status === "granted" || status === "declined",
    );
  },
});

/** Asks for something. Those who decide are told. */
export async function createRequest(request: NewRequest) {
  await client.POST("/requests", { body: request });
}

/** Takes back a request that is not decided yet. */
export async function withdrawRequest(id: string) {
  await client.DELETE("/requests/{id}", { params: { path: { id } } });
}

/** Grants a request, which gives at once what it asks for, or declines it. The one who asked gets the answer. */
export async function decideRequest(
  id: string,
  decision: components["schemas"]["Decision"],
): Promise<Request> {
  const { data } = await client.POST("/requests/{id}/decision", {
    params: { path: { id } },
    body: decision,
  });
  return data!;
}

/** Finds the status of a request, in the words that the pages have for it. */
export function getRequestStatus({ status }: Request) {
  return STATUSES[status];
}
