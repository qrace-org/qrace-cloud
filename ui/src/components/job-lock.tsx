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

import { useQuery } from "@tanstack/react-query";
import { EncryptedIcon } from "@/components/ui/encrypted-icon";
import type { Job } from "@/lib/api/jobs";
import { projectsQuery } from "@/lib/api/projects";

/** A lock behind the name of a job that is encrypted, unless a chip may still have something of its project in the clear. */
export function JobLock({ job }: { job: Job }) {
  const { data: projects } = useQuery({
    ...projectsQuery,
    enabled: job.is_encrypted,
  });
  const project = projects?.find(({ id }) => id === job.project_id);
  const isShown = job.is_encrypted && projects && !project?.has_clear_copies;

  return isShown ? <EncryptedIcon /> : null;
}
