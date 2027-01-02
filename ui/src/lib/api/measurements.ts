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

export type Measurement = components["schemas"]["Measurement"];
export type Signal = components["schemas"]["Signal"];

/** The measurements in the results file of a job. They stay as they are. */
export function getMeasurementsQuery(jobId: string) {
  return queryOptions({
    queryKey: ["measurements", jobId],
    queryFn: async () => {
      const { data } = await client.GET("/jobs/{id}/measurements", {
        params: { path: { id: jobId } },
      });
      return data!;
    },
    staleTime: Infinity,
  });
}

/** What was measured, thinned out if there is much of it. */
export function getSignalQuery(jobId: string, name: string) {
  return queryOptions({
    queryKey: ["measurements", jobId, name],
    queryFn: async () => {
      const { data } = await client.GET("/jobs/{id}/measurements/{name}", {
        params: { path: { id: jobId, name } },
      });
      return data!;
    },
    staleTime: Infinity,
  });
}
