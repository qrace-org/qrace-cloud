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


import { ProjectName } from "@/components/project-name";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { useCurrentProject } from "@/hooks/use-current-project";

/** Chooses the project that one works in, whose time the jobs take. */
export function ProjectSelect() {
  const { project, projects, chooseProject } = useCurrentProject();

  return (
    <Select value={project?.id ?? ""} onValueChange={chooseProject}>
      <SelectTrigger
        aria-label="Project"
        className="w-fit max-w-32 gap-2 rounded-lg bg-card sm:max-w-72"
      >
        <SelectValue placeholder="No project" />
      </SelectTrigger>
      <SelectContent>
        {projects.map((project) => (
          <SelectItem key={project.id} value={project.id}>
            <ProjectName project={project} />
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
