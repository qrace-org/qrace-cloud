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
import { getWholeList } from "./whole-list";

export type Token = components["schemas"]["Token"];
export type NewToken = components["schemas"]["NewToken"];
export type CreatedToken = components["schemas"]["CreatedToken"];

/** One's own tokens, the newest first. */
export const tokensQuery = queryOptions({
  queryKey: ["tokens"],
  queryFn: () =>
    getWholeList(async (part) => {
      const { data } = await client.GET("/tokens", {
        params: { query: part },
      });
      return data!.data;
    }),
});

/** What the cloud allows in a token. */
export const tokenRulesQuery = queryOptions({
  queryKey: ["token-rules"],
  queryFn: async () => (await client.GET("/token-rules")).data!,
});

/** Creates a token. Its `secret` is in this answer, and in no other. */
export async function createToken(token: NewToken): Promise<CreatedToken> {
  const { data } = await client.POST("/tokens", { body: token });
  return data!;
}

/** Deletes a token, which ends it at once. */
export async function deleteToken(id: string) {
  await client.DELETE("/tokens/{id}", { params: { path: { id } } });
}

export function getTokenStatus({ expires_at }: Token) {
  return Date.parse(expires_at) > Date.now() ? "active" : "expired";
}
