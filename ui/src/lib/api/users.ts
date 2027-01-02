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

export type User = components["schemas"]["User"];
export type UserPatch = components["schemas"]["UserPatch"];

/** The people who use the cloud, by email. Only administrators may ask. */
export const usersQuery = queryOptions({
  queryKey: ["users"],
  queryFn: () =>
    getWholeList(async (query) => {
      const { data } = await client.GET("/users", { params: { query } });
      return data!.data;
    }),
});

/** Changes what a user may do. */
export async function updateUser(id: string, patch: UserPatch) {
  await client.PATCH("/users/{id}", { params: { path: { id } }, body: patch });
}

/** Lets a user calibrate a chip, or no more, which cancels their bookings for that. */
export async function updateCalibrationAccess(
  id: string,
  device: string,
  isAllowed: boolean,
) {
  const params = { path: { id, device } };
  if (isAllowed) {
    await client.PUT("/users/{id}/calibration/{device}", { params });
  } else {
    await client.DELETE("/users/{id}/calibration/{device}", { params });
  }
}

/** Deletes a user, with all that is kept about them. */
export async function deleteUser(id: string) {
  await client.DELETE("/users/{id}", { params: { path: { id } } });
}

export function getUserStatus({ is_active }: User) {
  return is_active ? "active" : "disabled";
}
