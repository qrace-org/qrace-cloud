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

/** Where a browser gets all that the cloud holds about the one who is signed in. */
export const MY_DATA_ADDRESS = "/api/v1/me/data";

/** Who is signed in. */
export const meQuery = queryOptions({
  queryKey: ["me"],
  queryFn: async () => (await client.GET("/me")).data!,
});

/** The ways to sign in. */
export const providersQuery = queryOptions({
  queryKey: ["providers"],
  queryFn: async () => (await client.GET("/auth/providers")).data!,
});

/**
 * Makes the address that signs a browser in.
 *
 * @param provider - the name of the way to sign in
 * @param returnTo - the page to go to in the end, from its first `/`
 */
export function makeLoginAddress(provider: string, returnTo: string): string {
  const query = new URLSearchParams({ return_to: returnTo });
  return `/api/v1/auth/${encodeURIComponent(provider)}/login?${query}`;
}

/** Signs this browser out. */
export async function logOut() {
  await client.POST("/auth/logout");
}

/** Chooses whether the statistics tell which jobs are of the same user, for one's own. */
export async function setInStatistics(is_in_statistics: boolean) {
  await client.PUT("/me/statistics", { body: { is_in_statistics } });
}

/** Deletes one's account, with all that belongs to it. */
export async function deleteMe() {
  await client.DELETE("/me");
}
