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
import { ProjectLock } from "@/components/project-lock";
import { useCurrentProject } from "@/hooks/use-current-project";
import { devicesQuery } from "@/lib/api/devices";
import { Workspace } from "./components/workspace";

/** Writes the circuits of a project as files, runs them on a chip, and shows what they measured. The address says which job is open. */
export function RunPage() {
  const { data: chips } = useSuspenseQuery(devicesQuery);
  const { project } = useCurrentProject();

  return (
    <main className="p-4 sm:px-7">
      <h1 className="sr-only">Run</h1>
      {project ? (
        <ProjectLock key={project.id} project={project}>
          <Workspace
            projectId={project.id}
            isEncrypted={project.is_encrypted}
            chips={chips}
          />
        </ProjectLock>
      ) : (
        <p className="text-sm text-muted-foreground">No project</p>
      )}
    </main>
  );
}
