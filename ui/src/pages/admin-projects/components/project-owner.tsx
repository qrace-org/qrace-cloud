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

import { StatusBadge } from "@/components/ui/status-badge";
import type { ProjectRow } from "./columns";

/** Shows the email of the owner of a project, and marks one who is disabled. */
export function ProjectOwner({ project }: { project: ProjectRow }) {
  return (
    <span className="inline-flex flex-wrap items-center gap-2">
      {project.owner}
      {project.isOwnerDisabled && <StatusBadge status="disabled" />}
    </span>
  );
}
