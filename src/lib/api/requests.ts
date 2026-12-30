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

/** Asks for something. Those who decide are told. */
export async function createRequest(request: NewRequest) {
  await client.POST("/requests", { body: request });
}

/** Takes back a request that is not decided yet. */
export async function withdrawRequest(id: string) {
  await client.DELETE("/requests/{id}", { params: { path: { id } } });
}
