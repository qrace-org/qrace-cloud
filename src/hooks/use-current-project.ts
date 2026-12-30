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
import { meQuery } from "@/lib/api/auth";
import { projectsQuery } from "@/lib/api/projects";
import { useAppStore } from "@/lib/app-state";

/**
 * Finds the project that one works in: the one that was chosen, or else the one that is only theirs.
 *
 * @returns the project, all those that can be chosen, and what chooses one by its id
 */
export function useCurrentProject() {
  const { data } = useSuspenseQuery(projectsQuery);
  const { data: me } = useSuspenseQuery(meQuery);
  const { choice, chooseProject } = useAppStore();
  const chosenId = choice?.userId === me.id ? choice.projectId : undefined;
  const projects = data.filter((project) => project.is_active);
  const project =
    projects.find(({ id }) => id === chosenId) ??
    projects.find(({ is_personal }) => is_personal);
  return {
    project,
    projects,
    chooseProject: (id: string) => chooseProject(me.id, id),
  };
}
