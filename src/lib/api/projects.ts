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

export type Project = components["schemas"]["Project"];

/** One's own projects, by name. */
export const projectsQuery = queryOptions({
  queryKey: ["projects"],
  queryFn: async () => {
    const { data } = await client.GET("/projects", {
      params: { query: { limit: LIMIT } },
    });
    return data!.data;
  },
});
