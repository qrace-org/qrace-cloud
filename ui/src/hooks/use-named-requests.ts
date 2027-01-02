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


import { useSuspenseQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { projectsQuery } from "@/lib/api/projects";
import type { Request } from "@/lib/api/requests";

/** Puts the names in requests that one's own projects have everywhere else, as "Personal" for one's email. */
export function useNamedRequests(requests: Request[]): Request[] {
  const { data: projects } = useSuspenseQuery(projectsQuery);
  return useMemo(() => {
    const names = new Map(projects.map(({ id, name }) => [id, name]));
    return requests.map((request) => ({
      ...request,
      project_name:
        names.get(getProjectId(request)) ?? request.project_name,
    }));
  }, [requests, projects]);
}

/** @returns an empty string if it is about none, or about one that does not exist yet */
function getProjectId({ wish }: Request): string {
  return ("project_id" in wish && wish.project_id) || "";
}
