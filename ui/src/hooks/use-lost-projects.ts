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

import { useSuspenseQuery } from "@tanstack/react-query";
import { type LostProject, lostProjectsQuery } from "@/lib/api/encryption";
import { projectsQuery } from "@/lib/api/projects";

/** Lists the encrypted projects that only oneself can open, with the names that one's projects have everywhere. */
export function useLostProjects(): LostProject[] {
  const { data: lost } = useSuspenseQuery(lostProjectsQuery);
  const { data: projects } = useSuspenseQuery(projectsQuery);

  return lost.map((project) => {
    const own = projects.find(({ id }) => id === project.id);
    return { ...project, name: own?.name ?? project.name };
  });
}
