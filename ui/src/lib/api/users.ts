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

// the most that the cloud gives at once
const LIMIT = 200;

/** The people who use the cloud, by email. Only administrators may ask. */
export const usersQuery = queryOptions({
  queryKey: ["users"],
  queryFn: async () => {
    const { data } = await client.GET("/users", {
      params: { query: { limit: LIMIT } },
    });
    return data!.data;
  },
});
