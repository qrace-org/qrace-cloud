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

import { useQuery } from "@tanstack/react-query";
import { ProjectName } from "@/components/project-name";
import { DetailItem } from "@/components/ui/detail-item";
import { useEmails } from "@/hooks/use-emails";
import type { Job } from "@/lib/api/jobs";
import { allProjectsQuery } from "@/lib/api/projects";

/** Shows an administrator whose a job of another is, and how large, as its content is not for them. */
export function OtherUserDetails({ job }: { job: Job }) {
  const emails = useEmails();
  const { data: projects } = useQuery(allProjectsQuery);
  const email = job.user_id && emails.get(job.user_id);
  const project = projects?.find(({ id }) => id === job.project_id);

  return (
    <>
      {email && <DetailItem label="User">{email}</DetailItem>}
      {project && (
        <DetailItem label="Project">
          <ProjectName project={project} />
        </DetailItem>
      )}
      {job.circuit_count != null && (
        <DetailItem label="Circuits">{job.circuit_count}</DetailItem>
      )}
    </>
  );
}
